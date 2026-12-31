// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From the archive to a package: which files belong to it, and what their numbers mean.

use super::package::{Clip, Content, Group, Lattice, Package, Pick, Wrap};
use super::parse;
use crate::xml::{Event, Xml, decoded, inside};
use crate::zip::Archive;
use crate::{Error, Model};
use std::collections::{BTreeMap, BTreeSet};

/// The triangles of a 3MF file at the places where they are to be made, in millimetres. The file may have up to 1 GB of
/// contents; `read_package` takes another limit, and gives all that the file says.
///
/// Supports are left out, and beams become lines unless the file shows them with triangles; `Model::left_out` says so.
pub fn read(data: &[u8]) -> Result<Model, Error> {
    read_package(data, 1 << 30)?.model()
}

/// All that a 3MF file says. An error for one whose contents together have more than `most` bytes, and for one that needs
/// an extension that is not read, such as encryption.
pub fn read_package(data: &[u8], most: usize) -> Result<Package, Error> {
    let archive = Archive::open(data)?;
    let mut reader = Reader { names: Names::of(&archive), archive, left: most, links: Links::default() };
    let (root, thumbnail) = reader.root()?;
    reader.links.file(&root);
    let mut package = Package::default();
    let mut read = 0;
    // Files name further files, each of which is read once
    while let Some(path) = reader.links.files.get(read).cloned() {
        let bytes = reader.bytes(&path)?;
        let at = |error: Error| Error::new(format!("{path}, {}", error.place), error.message);
        let text = decoded(&bytes).map_err(at)?;
        parse::file(&text, read, &mut package, &mut reader.links).map_err(at)?;
        read += 1;
    }
    reader.links.settle(&mut package)?;
    for picture in &mut package.pictures {
        let Wrap { name, data, .. } = picture;
        *data = reader.bytes(name)?;
    }
    if let Some(name) = thumbnail
        && let Ok(data) = reader.bytes(&name)
    {
        package.thumbnail = Some((name, data));
    }
    Ok(package)
}

struct Reader<'a> {
    archive: Archive<'a>,
    names: Names,
    /// How many bytes may still be unpacked.
    left: usize,
    links: Links,
}

/// The names in the archive by their small letters: 3MF makes no difference between small and capital ones.
struct Names(BTreeMap<String, String>);

impl Names {
    fn of(archive: &Archive) -> Names {
        Names(archive.names().map(|name| (name.to_ascii_lowercase(), name.to_string())).collect())
    }
}

/// A name inside the package without the "/" in front, and with the letters that "%20" and the like stand for.
pub(crate) fn plain(path: &str) -> String {
    let path = path.trim().trim_start_matches('/');
    if !path.contains('%') {
        return path.to_string();
    }
    let bytes = path.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%').then(|| path.get(at + 1..at + 3)).flatten();
        if let Some(byte) = code.and_then(|code| u8::from_str_radix(code, 16).ok()) {
            out.push(byte);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| path.to_string())
}

impl Reader<'_> {
    fn bytes(&mut self, path: &str) -> Result<Vec<u8>, Error> {
        let name = self.names.0.get(&path.to_ascii_lowercase()).map_or(path, String::as_str);
        let bytes = self.archive.read(name, self.left)?;
        self.left -= bytes.len();
        Ok(bytes)
    }

    /// The main file and the small picture, as the list of the package names them.
    fn root(&mut self) -> Result<(String, Option<String>), Error> {
        let (mut root, mut thumbnail) = (None, None);
        if self.names.0.contains_key("_rels/.rels") {
            let bytes = self.bytes("_rels/.rels")?;
            let at = |error: Error| Error::new(format!("_rels/.rels, {}", error.place), error.message);
            let text = decoded(&bytes).map_err(at)?;
            let mut xml = Xml::new(&text);
            while xml.next().map_err(at)? != Event::Done {
                inside(&mut xml, |xml, tag| {
                    let kind = xml.get(&tag, "Type")?.unwrap_or_default();
                    let target = xml.get(&tag, "Target")?.map(|target| plain(&target));
                    if kind.ends_with("/3dmodel") {
                        root = root.take().or(target);
                    } else if kind.ends_with("/thumbnail") {
                        thumbnail = thumbnail.take().or(target);
                    }
                    xml.skip()
                })
                .map_err(at)?;
            }
        }
        // Some programs forget the list, or name a file in it that is not there
        let root = root.filter(|root| self.names.0.contains_key(&root.to_ascii_lowercase()));
        let first = || self.names.0.iter().find(|(small, _)| small.ends_with(".model")).map(|(_, name)| name.clone());
        let root =
            root.or_else(first).ok_or_else(|| Error::new("the archive", "this is no 3MF file: it has no model"))?;
        Ok((root, thumbnail))
    }
}

/// What a number can stand for in a file.
#[derive(Clone, Copy, Debug)]
pub(super) enum Named {
    Group(usize),
    Picture(usize),
    Stack(usize),
    Object(usize),
}

/// The numbers of things in the files. What is named comes later in a file, or in another one, so the package first holds
/// the numbers of the links, and `settle` puts in what they lead to.
#[derive(Default)]
pub(super) struct Links {
    /// The files that are to be read, in the order in which they were named.
    pub files: Vec<String>,
    numbers: BTreeMap<String, usize>,
    links: Vec<(usize, u32)>,
    known: BTreeMap<(usize, u32), usize>,
    found: BTreeMap<(usize, u32), Named>,
    /// How shiny the materials with this list of properties are: metalness and roughness for each.
    pub shine: BTreeMap<(usize, u32), Vec<(f64, f64)>>,
    /// Groups of materials with the list for them.
    pub shiny: Vec<(usize, (usize, u32))>,
}

impl Links {
    /// The number of a file, which is read later when it is new.
    pub fn file(&mut self, path: &str) -> usize {
        let small = path.to_ascii_lowercase();
        *self.numbers.entry(small).or_insert_with(|| {
            self.files.push(path.to_string());
            self.files.len() - 1
        })
    }

    /// The number of the link to the thing with this number in a file.
    pub fn to(&mut self, file: usize, id: u32) -> usize {
        *self.known.entry((file, id)).or_insert_with(|| {
            self.links.push((file, id));
            self.links.len() - 1
        })
    }

    /// Says what a number of a file stands for. False when it stood for something already.
    pub fn name(&mut self, file: usize, id: u32, what: Named) -> bool {
        self.found.insert((file, id), what).is_none()
    }

    fn wrong(&self, link: usize, what: &str) -> Error {
        let (file, id) = self.links[link];
        Error::new(self.files[file].clone(), format!("there is no {what} with the number {id}, and something names it"))
    }

    fn group(&self, link: usize) -> Result<usize, Error> {
        match self.found.get(&self.links[link]) {
            Some(Named::Group(number)) => Ok(*number),
            _ => Err(self.wrong(link, "list of colours or materials")),
        }
    }

    fn object(&self, link: usize) -> Result<usize, Error> {
        match self.found.get(&self.links[link]) {
            Some(Named::Object(number)) => Ok(*number),
            _ => Err(self.wrong(link, "object")),
        }
    }

    fn stack(&self, link: usize) -> Result<usize, Error> {
        match self.found.get(&self.links[link]) {
            Some(Named::Stack(number)) => Ok(*number),
            _ => Err(self.wrong(link, "stack of slices")),
        }
    }

    /// Puts the numbers of the package in the place of those of the links.
    fn settle(&self, package: &mut Package) -> Result<(), Error> {
        for (group, list) in &self.shiny {
            let Some(shine) = self.shine.get(list) else { continue };
            if let Group::Base(looks) = &mut package.groups[*group] {
                for (look, &(metalness, roughness)) in looks.iter_mut().zip(shine) {
                    (look.metalness, look.roughness) = (metalness, roughness);
                }
            }
        }
        for group in &mut package.groups {
            match group {
                Group::Base(_) | Group::Colours(_) => {}
                Group::Places { picture, .. } => match self.found.get(&self.links[*picture]) {
                    Some(Named::Picture(number)) => *picture = *number,
                    _ => return Err(self.wrong(*picture, "picture")),
                },
                Group::Mixed { base, .. } => *base = self.group(*base)?,
                Group::Several { layers, .. } => {
                    for layer in layers {
                        *layer = self.group(*layer)?;
                    }
                }
            }
        }
        package.check_groups()?;
        let sizes: Vec<usize> = package.groups.iter().map(Group::len).collect();
        for stack in &mut package.stacks {
            for other in &mut stack.others {
                *other = self.stack(*other)?;
            }
        }
        for object in &mut package.objects {
            let name = object.name.clone();
            let settle = |pick: &mut Option<Pick>| -> Result<(), Error> {
                if let Some(pick) = pick {
                    pick.group = self.group(pick.group)?;
                    let size = sizes[pick.group];
                    if let Some(entry) = pick.entries.iter().find(|&&entry| entry >= size) {
                        return Err(Error::new(&name, format!("it has colour {entry} of a list with {size}")));
                    }
                }
                Ok(())
            };
            settle(&mut object.pick)?;
            if let Some(stack) = &mut object.stack {
                *stack = self.stack(*stack)?;
            }
            match &mut object.content {
                Content::Parts(parts) => {
                    for part in parts {
                        part.object = self.object(part.object)?;
                    }
                }
                Content::Mesh { picks, lattice, .. } => {
                    picks.iter_mut().try_for_each(settle)?;
                    let Some(lattice) = lattice else { continue };
                    let Lattice { beams, balls, clip, shown, pick, .. } = &mut **lattice;
                    settle(pick)?;
                    beams.iter_mut().map(|beam| &mut beam.pick).try_for_each(settle)?;
                    balls.iter_mut().map(|ball| &mut ball.pick).try_for_each(settle)?;
                    if let Some(Clip::Inside(other) | Clip::Outside(other)) = clip {
                        *other = self.object(*other)?;
                    }
                    if let Some(shown) = shown {
                        *shown = self.object(*shown)?;
                    }
                }
            }
        }
        for item in &mut package.items {
            item.object = self.object(item.object)?;
        }
        package.check()
    }
}

impl Group {
    /// How many entries it has.
    pub(super) fn len(&self) -> usize {
        match self {
            Group::Base(looks) => looks.len(),
            Group::Colours(colours) => colours.len(),
            Group::Places { places, .. } => places.len(),
            Group::Mixed { parts, .. } => parts.len(),
            Group::Several { picks, .. } => picks.len(),
        }
    }
}

impl Package {
    /// The groups hold together, and none leads back to itself.
    pub(super) fn check_groups(&self) -> Result<(), Error> {
        for (number, group) in self.groups.iter().enumerate() {
            let wrong = |what: &str| Err(Error::new(format!("list {number} of colours or materials"), what));
            match group {
                Group::Base(_) | Group::Colours(_) => {}
                Group::Places { picture, .. } if *picture < self.pictures.len() => {}
                Group::Places { .. } => return wrong("its picture is not there"),
                Group::Mixed { base, materials, parts } => {
                    let Some(Group::Base(looks)) = self.groups.get(*base) else {
                        return wrong("a mixture is made of materials only");
                    };
                    if materials.is_empty() || materials.iter().any(|&material| material >= looks.len()) {
                        return wrong("it mixes a material that is not there");
                    }
                    if parts.iter().any(|parts| parts.len() > materials.len()) {
                        return wrong("a mixture has more parts than materials");
                    }
                }
                Group::Several { layers, picks, .. } => {
                    let mut sizes = Vec::new();
                    for &layer in layers {
                        match self.groups.get(layer) {
                            None => return wrong("one of its lists is not there"),
                            Some(Group::Several { .. }) => {
                                return wrong("lists of several properties lie in each other");
                            }
                            Some(group) => sizes.push(group.len()),
                        }
                    }
                    // A shorter entry means the first one of the lists behind
                    let fits = |pick: &Vec<usize>| {
                        pick.len() <= sizes.len()
                            && sizes.iter().enumerate().all(|(i, &size)| pick.get(i).unwrap_or(&0) < &size)
                    };
                    if !picks.iter().all(fits) {
                        return wrong("an entry names a property that is not there");
                    }
                }
            }
        }
        Ok(())
    }

    /// Everything that the writer and `model` rely on.
    pub(super) fn check(&self) -> Result<(), Error> {
        self.check_groups()?;
        for (number, stack) in self.stacks.iter().enumerate() {
            let wrong = |what: &str| Err(Error::new(format!("stack {number} of slices"), what));
            if !stack.slices.is_empty() && !stack.others.is_empty() {
                return wrong("it has slices of its own and names other stacks");
            }
            for other in &stack.others {
                if self.stacks.get(*other).is_none_or(|other| !other.others.is_empty()) {
                    return wrong("it names a stack that names others, or is not there");
                }
            }
            let heights = std::iter::once(stack.bottom).chain(stack.slices.iter().map(|slice| slice.top));
            if !heights.is_sorted() {
                return wrong("a slice ends below the one before it");
            }
        }
        for object in &self.objects {
            self.check_object(object)?;
        }
        if let Some(item) = self.items.iter().find(|item| item.object >= self.objects.len()) {
            return Err(Error::new("the package", format!("there is no object {}", item.object)));
        }
        self.order().map(|_| ())
    }

    fn check_object(&self, object: &super::Thing) -> Result<(), Error> {
        let wrong = |what: &str| Err(Error::new(&object.name, what));
        let known = |pick: &Pick| {
            self.groups.get(pick.group).is_some_and(|group| pick.entries.iter().all(|&entry| entry < group.len()))
        };
        if object.stack.is_some_and(|stack| stack >= self.stacks.len()) {
            return wrong("its slices are not there");
        }
        if object.pick.is_some_and(|pick| !known(&pick)) {
            return wrong("its colour is not there");
        }
        match &object.content {
            Content::Parts(parts) => {
                if parts.iter().any(|part| part.object >= self.objects.len()) {
                    return wrong("one of its parts is not there");
                }
            }
            Content::Mesh { points, triangles, picks, sets, lattice } => {
                if triangles.iter().flatten().any(|&corner| corner as usize >= points.len()) {
                    return wrong("a triangle names a point that is not there");
                }
                if !points.iter().all(|p| p.is_finite()) {
                    return wrong("a point is not a number");
                }
                if !(picks.is_empty() || picks.len() == triangles.len()) || !picks.iter().flatten().all(known) {
                    return wrong("a triangle has a colour that is not there, or not every one has an entry for it");
                }
                if sets.iter().flat_map(|set| &set.members).any(|&member| member >= triangles.len()) {
                    return wrong("a set names a triangle that is not there");
                }
                if let Some(lattice) = lattice {
                    self.check_lattice(&object.name, lattice, points.len())?;
                }
            }
        }
        Ok(())
    }

    fn check_lattice(&self, name: &str, lattice: &Lattice, points: usize) -> Result<(), Error> {
        let wrong = |what: &str| Err(Error::new(name, what));
        let named = lattice.beams.iter().flat_map(|beam| beam.ends).chain(lattice.balls.iter().map(|ball| ball.point));
        if named.into_iter().any(|point| point as usize >= points) {
            return wrong("a beam or a ball names a point that is not there");
        }
        if lattice.beams.iter().any(|beam| beam.ends[0] == beam.ends[1]) {
            return wrong("a beam ends where it begins");
        }
        let mut radii =
            lattice.beams.iter().flat_map(|beam| beam.radii).chain(lattice.balls.iter().map(|ball| ball.radius));
        if !radii.all(|radius| radius.is_finite() && radius > 0.0) {
            return wrong("a beam or a ball without a radius");
        }
        let fits = |set: &super::Set| {
            set.members.iter().all(|&beam| beam < lattice.beams.len())
                && set.balls.iter().all(|&ball| ball < lattice.balls.len())
        };
        if !lattice.sets.iter().all(fits) {
            return wrong("a set names a beam or a ball that is not there");
        }
        let others =
            lattice.clip.map(|(Clip::Inside(other) | Clip::Outside(other))| other).into_iter().chain(lattice.shown);
        for other in others {
            let content = self.objects.get(other).map(|object| &object.content);
            if !matches!(content, Some(Content::Mesh { lattice: None, .. })) {
                return wrong("the object that cuts or shows its lattice has to be one of triangles alone");
            }
        }
        Ok(())
    }

    /// The numbers of the objects, each one behind all those that it names. An error when one holds itself.
    pub(super) fn order(&self) -> Result<Vec<usize>, Error> {
        let mut order = Vec::new();
        let (mut done, mut around) = (vec![false; self.objects.len()], BTreeSet::new());
        for first in 0..self.objects.len() {
            // Each one is met twice: when it begins, and when all below it are done
            let mut left = vec![(first, false)];
            while let Some((number, ends)) = left.pop() {
                if ends {
                    around.remove(&number);
                    done[number] = true;
                    order.push(number);
                } else if !done[number] {
                    if !around.insert(number) {
                        return Err(Error::new(&self.objects[number].name, "this object holds itself"));
                    }
                    left.push((number, true));
                    let below: Vec<usize> = match &self.objects[number].content {
                        Content::Parts(parts) => parts.iter().map(|part| part.object).collect(),
                        Content::Mesh { lattice: Some(lattice), .. } => {
                            let clip = lattice.clip.map(|(Clip::Inside(other) | Clip::Outside(other))| other);
                            clip.into_iter().chain(lattice.shown).collect()
                        }
                        Content::Mesh { .. } => Vec::new(),
                    };
                    left.extend(below.into_iter().rev().filter(|&other| !done[other]).map(|other| (other, false)));
                }
            }
        }
        Ok(order)
    }
}
