// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From a package to an archive.

use super::package::{Beam, Blend, Cap, Clip, Content, Group, Kind, Lattice, Package, Pick, Set, Stack, Thing, Tile};
use super::parse::{BALLS, BEAMS, CORE, MATERIALS, PRODUCTION, SETS, SLICES};
use super::{hexadecimal, trimmed};
use crate::text::{count, decimal};
use crate::xml::xml;
use crate::zip::{self, File};
use crate::{Error, Model, Unit, sha256};
use num::{Matrix, Vec3};
use std::collections::BTreeSet;
use std::fmt::Write;

const MAIN: &str = "3D/3dmodel.model";
const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
const LINK: &str = "http://schemas.microsoft.com/3dmanufacturing/2013/01";
const THUMBNAIL: &str = "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail";

/// A 3MF file of a model, which counts in `unit`. A part with colours at its corners loses its looks, because a triangle
/// has one property in this format. Normals and lines are left out.
///
/// An error when a place mirrors its part, and for a part without triangles.
pub fn write_model(model: &Model, unit: Unit) -> Result<Vec<u8>, Error> {
    Package::of(model, unit)?.write()
}

impl Package {
    /// The bytes of the file. The same package gives the same bytes.
    ///
    /// An error when the package does not hold together, an object of the main file is a part of one in another file, or
    /// a place mirrors an object. Where one thing has a lasting name (`id`) or stands in a file of its own, all others
    /// need such a name too: those that have none get one that follows from the package.
    pub fn write(&self) -> Result<Vec<u8>, Error> {
        self.check()?;
        self.check_for_file()?;
        let writer = Writer::new(self)?;
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        for (number, name) in writer.files.iter().enumerate() {
            files.push((name.clone(), writer.model(number)?));
        }
        for picture in &self.pictures {
            files.push((picture.name.clone(), picture.data.clone()));
        }
        files.extend(self.thumbnail.clone());
        let mut links = links([(format!("/{MAIN}"), format!("{LINK}/3dmodel"))]);
        if let Some((name, _)) = &self.thumbnail {
            links =
                self::links([(format!("/{MAIN}"), format!("{LINK}/3dmodel")), (format!("/{name}"), THUMBNAIL.into())]);
        }
        let mut all = vec![("[Content_Types].xml".to_string(), types(&files)), ("_rels/.rels".to_string(), links)];
        for (number, name) in writer.files.iter().enumerate() {
            let used = &writer.used[number];
            let pictures = used.pictures.iter().map(|&picture| (self.pictures[picture].name.as_str(), "3dtexture"));
            let further = writer.files[1..].iter().filter(|_| number == 0).map(|name| (name.as_str(), "3dmodel"));
            let targets: Vec<_> =
                further.chain(pictures).map(|(name, kind)| (format!("/{name}"), format!("{LINK}/{kind}"))).collect();
            if !targets.is_empty() {
                let (folder, file) = name.rsplit_once('/').map_or(("", name.as_str()), |(folder, file)| (folder, file));
                let place = if folder.is_empty() { String::new() } else { format!("{folder}/") };
                all.push((format!("{place}_rels/{file}.rels"), self::links(targets)));
            }
        }
        all.extend(files);
        let is_packed =
            |name: &str| ![".png", ".jpg", ".jpeg"].iter().any(|end| name.to_ascii_lowercase().ends_with(end));
        let files: Vec<File> =
            all.iter().map(|(name, data)| File { name, data, compressed: is_packed(name) }).collect();
        zip::write(&files)
    }

    /// What a package can hold and a file not.
    fn check_for_file(&self) -> Result<(), Error> {
        if self.items.is_empty() {
            return Err(Error::new("the package", "there is nothing to write"));
        }
        let mirrored = |place: &Option<Matrix>| place.is_some_and(|place| place.determinant() <= 0.0);
        for object in &self.objects {
            let wrong = |what: &str| Err(Error::new(&object.name, what));
            if object.stack.is_some_and(|stack| self.stacks[stack].file != object.file) {
                return wrong("an object and its slices have to be in the same file");
            }
            match &object.content {
                Content::Parts(parts) if parts.is_empty() => return wrong("an object without parts"),
                Content::Parts(parts) => {
                    if parts.iter().any(|part| mirrored(&part.place)) {
                        return wrong("a 3MF file cannot mirror a body at its place");
                    }
                    // A file other than the main one cannot name files
                    if object.file.is_some() && parts.iter().any(|part| self.objects[part.object].file != object.file) {
                        return wrong("an object outside of the main file has to have its parts in its own file");
                    }
                }
                Content::Mesh { triangles, lattice, .. } => {
                    let others = lattice.iter().flat_map(|lattice| {
                        let clip = lattice.clip.map(|(Clip::Inside(other) | Clip::Outside(other))| other);
                        clip.into_iter().chain(lattice.shown)
                    });
                    if others.into_iter().any(|other| self.objects[other].file != object.file) {
                        return wrong("the objects that cut and show a lattice have to be in its file");
                    }
                    if triangles.is_empty() && lattice.as_ref().is_none_or(|lattice| lattice.beams.is_empty()) {
                        return wrong("the part has no triangles");
                    }
                }
            }
        }
        if let Some(item) = self.items.iter().find(|item| mirrored(&item.place)) {
            let name = &self.objects[item.object].name;
            return Err(Error::new(name, "a 3MF file cannot mirror a body at its place"));
        }
        if self.items.iter().any(|item| self.objects[item.object].kind == Kind::Other) {
            return Err(Error::new("the package", "an object of the kind \"other\" is not made by itself"));
        }
        Ok(())
    }
}

/// `[Content_Types].xml`: what the endings of the names mean.
fn types(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = HEAD.to_string();
    out += "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n";
    let mut line = |ending: &str, kind: &str| {
        let _ = writeln!(out, "  <Default Extension=\"{ending}\" ContentType=\"{kind}\"/>");
    };
    line("rels", "application/vnd.openxmlformats-package.relationships+xml");
    line("model", "application/vnd.ms-package.3dmanufacturing-3dmodel+xml");
    for (ending, kind) in [("png", "image/png"), ("jpg", "image/jpeg"), ("jpeg", "image/jpeg")] {
        if files.iter().any(|(name, _)| name.to_ascii_lowercase().ends_with(&format!(".{ending}"))) {
            line(ending, kind);
        }
    }
    out += "</Types>\n";
    out.into_bytes()
}

fn links(targets: impl IntoIterator<Item = (String, String)>) -> Vec<u8> {
    let mut out = HEAD.to_string();
    out += "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n";
    for (i, (target, kind)) in targets.into_iter().enumerate() {
        let _ = writeln!(out, "  <Relationship Target=\"{}\" Id=\"rel{i}\" Type=\"{kind}\"/>", xml(&target));
    }
    out += "</Relationships>\n";
    out.into_bytes()
}

/// What the objects of one file name. Each file has its own copies, because numbers count in their file only.
#[derive(Default)]
struct Used {
    groups: BTreeSet<usize>,
    pictures: BTreeSet<usize>,
    stacks: BTreeSet<usize>,
    objects: Vec<usize>,
}

struct Writer<'a> {
    package: &'a Package,
    files: Vec<String>,
    used: Vec<Used>,
    /// Whether things have lasting names.
    named: bool,
}

impl<'a> Writer<'a> {
    fn new(package: &'a Package) -> Result<Writer<'a>, Error> {
        let mut files: Vec<String> = vec![MAIN.into()];
        let named = package.objects.iter().any(|object| object.id.is_some() || object.file.is_some())
            || package.items.iter().any(|item| item.id.is_some());
        let mut used = vec![Used::default()];
        let mut file_of = |file: &Option<String>, used: &mut Vec<Used>| {
            let Some(file) = file else { return 0 };
            files.iter().position(|known| known == file).unwrap_or_else(|| {
                files.push(file.clone());
                used.push(Used::default());
                files.len() - 1
            })
        };
        for (number, stack) in package.stacks.iter().enumerate() {
            let file = file_of(&stack.file, &mut used);
            used[file].stacks.insert(number);
        }
        for number in package.order()? {
            let object = &package.objects[number];
            let file = file_of(&object.file, &mut used);
            let used = &mut used[file];
            used.objects.push(number);
            let mut groups: BTreeSet<usize> = object.pick.iter().map(|pick| pick.group).collect();
            if let Content::Mesh { picks, lattice, .. } = &object.content {
                groups.extend(picks.iter().flatten().map(|pick| pick.group));
                if let Some(lattice) = lattice {
                    let beams = lattice.beams.iter().map(|beam| beam.pick);
                    let picks = beams.chain(lattice.balls.iter().map(|ball| ball.pick)).chain([lattice.pick]);
                    groups.extend(picks.flatten().map(|pick| pick.group));
                }
            }
            let mut left: Vec<usize> = groups.into_iter().collect();
            while let Some(group) = left.pop() {
                if used.groups.insert(group) {
                    match &package.groups[group] {
                        Group::Base(_) | Group::Colours(_) => {}
                        Group::Places { picture, .. } => {
                            used.pictures.insert(*picture);
                        }
                        Group::Mixed { base, .. } => left.push(*base),
                        Group::Several { layers, .. } => left.extend(layers),
                    }
                }
            }
        }
        Ok(Writer { package, files, used, named })
    }

    // Every kind of thing has numbers of its own, from 1 on, the same ones in all files
    fn group(&self, group: usize) -> usize {
        1 + group
    }

    fn shine(&self, group: usize) -> usize {
        1 + self.package.groups.len() + group
    }

    fn picture(&self, picture: usize) -> usize {
        1 + 2 * self.package.groups.len() + picture
    }

    fn stack(&self, stack: usize) -> usize {
        self.picture(self.package.pictures.len()) + stack
    }

    fn object(&self, object: usize) -> usize {
        self.stack(self.package.stacks.len()) + object
    }

    /// The lasting name of a thing, or one that follows from its place in the package.
    fn uuid(&self, own: Option<&String>, kind: &str, number: usize) -> String {
        if !self.named {
            return String::new();
        }
        let made = || {
            let names: Vec<&str> = self.package.objects.iter().map(|object| object.name.as_str()).collect();
            let hash = sha256(format!("{kind} {number} {}", names.join("\n")).as_bytes());
            let mut digits: Vec<char> = hash.to_string().chars().take(32).collect();
            // Version 8 of RFC 9562: a name made in a way of its own
            digits[12] = '8';
            digits[16] = 'a';
            let part = |range: std::ops::Range<usize>| digits[range].iter().collect::<String>();
            [part(0..8), part(8..12), part(12..16), part(16..20), part(20..32)].join("-")
        };
        format!(" p:UUID=\"{}\"", xml(&own.cloned().unwrap_or_else(made)))
    }

    fn model(&self, file: usize) -> Result<Vec<u8>, Error> {
        let package = self.package;
        let used = &self.used[file];
        let unit = package.unit;
        let mut out = HEAD.to_string();
        let _ = write!(out, "<model unit=\"{}\" xml:lang=\"en-US\" xmlns=\"{CORE}\"", unit.name());
        let objects = || used.objects.iter().map(|&number| &package.objects[number]);
        let lattices = || {
            objects().filter_map(|object| match &object.content {
                Content::Mesh { lattice, .. } => lattice.as_ref(),
                Content::Parts(_) => None,
            })
        };
        let has_sets = |object: &Thing| matches!(&object.content, Content::Mesh { sets, .. } if !sets.is_empty());
        let is_plain = |group: &Group| matches!(group, Group::Base(looks) if !shines(looks));
        let rough = objects().any(|object| object.rough);
        let balls = lattices().any(|lattice| !lattice.balls.is_empty());
        let files = self.files.len() > 1;
        let extensions = [
            ("t", SETS, objects().any(has_sets), false),
            ("m", MATERIALS, used.groups.iter().any(|&group| !is_plain(&package.groups[group])), false),
            ("p", PRODUCTION, self.named, files),
            ("s", SLICES, !used.stacks.is_empty(), rough),
            ("b", BEAMS, lattices().next().is_some(), true),
            ("b2", BALLS, balls, true),
        ];
        let mut needed = Vec::new();
        for (short, space, is_used, is_needed) in extensions {
            if is_used {
                let _ = write!(out, " xmlns:{short}=\"{space}\"");
                if is_needed {
                    needed.push(short);
                }
            }
        }
        if !needed.is_empty() {
            let _ = write!(out, " requiredextensions=\"{}\"", needed.join(" "));
        }
        out += ">\n";
        if file == 0 {
            for (name, text) in &package.facts {
                let _ = writeln!(out, "  <metadata name=\"{}\">{}</metadata>", xml(name), xml(text));
            }
        }
        out += "  <resources>\n";
        self.properties(&mut out, used);
        let mut out = out.into_bytes();
        let (own, references): (Vec<usize>, Vec<usize>) =
            used.stacks.iter().partition(|&&stack| package.stacks[stack].others.is_empty());
        for number in own.into_iter().chain(references) {
            self.slices(&mut out, number, &package.stacks[number]);
        }
        for &number in &used.objects {
            self.thing(&mut out, number, &package.objects[number]);
        }
        let mut end = "  </resources>\n".to_string();
        if file == 0 {
            let _ = writeln!(end, "  <build{}>", self.uuid(None, "build", 0));
            for (i, item) in package.items.iter().enumerate() {
                let _ = write!(end, "    <item objectid=\"{}\"{}", self.object(item.object), self.path(0, item.object));
                if let Some(place) = &item.place {
                    let _ = write!(end, " transform=\"{}\"", transform(place, unit));
                }
                if !item.number.is_empty() {
                    let _ = write!(end, " partnumber=\"{}\"", xml(&item.number));
                }
                let _ = writeln!(end, "{}/>", self.uuid(item.id.as_ref(), "item", i));
            }
            end += "  </build>\n";
        } else {
            end += "  <build/>\n";
        }
        end += "</model>\n";
        out.extend_from_slice(end.as_bytes());
        Ok(out)
    }

    /// The words that name the file of an object, where it is another one.
    fn path(&self, file: usize, object: usize) -> String {
        match &self.package.objects[object].file {
            Some(name) if self.files[file] != *name => format!(" p:path=\"/{}\"", xml(name)),
            _ => String::new(),
        }
    }

    /// Pictures and groups, each behind those that it names.
    fn properties(&self, out: &mut String, used: &Used) {
        let package = self.package;
        for &number in &used.pictures {
            let picture = &package.pictures[number];
            let kind = if picture.data.starts_with(b"\xff\xd8") { "image/jpeg" } else { "image/png" };
            let (id, name) = (self.picture(number), xml(&picture.name));
            let _ = write!(out, "    <m:texture2d id=\"{id}\" path=\"/{name}\" contenttype=\"{kind}\"");
            for (name, tile) in ["tilestyleu", "tilestylev"].into_iter().zip(picture.tiles) {
                let style = match tile {
                    Tile::Wrap => continue,
                    Tile::Mirror => "mirror",
                    Tile::Clamp => "clamp",
                    Tile::None => "none",
                };
                let _ = write!(out, " {name}=\"{style}\"");
            }
            *out += "/>\n";
        }
        let rank = |group: &Group| match group {
            Group::Several { .. } => 2,
            Group::Mixed { .. } => 1,
            _ => 0,
        };
        let mut groups: Vec<usize> = used.groups.iter().copied().collect();
        groups.sort_by_key(|&group| rank(&package.groups[group]));
        for number in groups {
            let id = self.group(number);
            let words = |numbers: &[usize]| numbers.iter().map(usize::to_string).collect::<Vec<_>>().join(" ");
            match &package.groups[number] {
                Group::Base(looks) => {
                    let mut display = String::new();
                    if shines(looks) {
                        let list = self.shine(number);
                        display = format!(" displaypropertiesid=\"{list}\"");
                        let _ = writeln!(out, "    <m:pbmetallicdisplayproperties id=\"{list}\">");
                        for look in looks {
                            let (name, metalness, roughness) = (xml(&look.color.name), look.metalness, look.roughness);
                            let _ = write!(out, "      <m:pbmetallic name=\"{name}\"");
                            let _ = writeln!(out, " metallicness=\"{metalness}\" roughness=\"{roughness}\"/>");
                        }
                        *out += "    </m:pbmetallicdisplayproperties>\n";
                    }
                    let _ = writeln!(out, "    <basematerials id=\"{id}\"{display}>");
                    for look in looks {
                        let (name, colour) = (xml(&look.color.name), hexadecimal(&look.color));
                        let _ = writeln!(out, "      <base name=\"{name}\" displaycolor=\"{colour}\"/>");
                    }
                    *out += "    </basematerials>\n";
                }
                Group::Colours(colours) => {
                    let _ = writeln!(out, "    <m:colorgroup id=\"{id}\">");
                    for [r, g, b, a] in colours {
                        let cover = if *a == 255 { String::new() } else { format!("{a:02X}") };
                        let _ = writeln!(out, "      <m:color color=\"#{r:02X}{g:02X}{b:02X}{cover}\"/>");
                    }
                    *out += "    </m:colorgroup>\n";
                }
                Group::Places { picture, places } => {
                    let _ = writeln!(out, "    <m:texture2dgroup id=\"{id}\" texid=\"{}\">", self.picture(*picture));
                    for [u, v] in places {
                        let _ = writeln!(out, "      <m:tex2coord u=\"{u}\" v=\"{v}\"/>");
                    }
                    *out += "    </m:texture2dgroup>\n";
                }
                Group::Mixed { base, materials, parts } => {
                    let (base, materials) = (self.group(*base), words(materials));
                    let _ = write!(out, "    <m:compositematerials id=\"{id}\" matid=\"{base}\"");
                    let _ = writeln!(out, " matindices=\"{materials}\">");
                    for parts in parts {
                        let parts: Vec<String> = parts.iter().map(f64::to_string).collect();
                        let _ = writeln!(out, "      <m:composite values=\"{}\"/>", parts.join(" "));
                    }
                    *out += "    </m:compositematerials>\n";
                }
                Group::Several { layers, blends, picks } => {
                    let layers: Vec<usize> = layers.iter().map(|&layer| self.group(layer)).collect();
                    let _ = write!(out, "    <m:multiproperties id=\"{id}\" pids=\"{}\"", words(&layers));
                    if blends.contains(&Blend::Multiply) {
                        let name = |blend: &Blend| if *blend == Blend::Multiply { "multiply" } else { "mix" };
                        let names: Vec<&str> = blends.iter().map(name).collect();
                        let _ = write!(out, " blendmethods=\"{}\"", names.join(" "));
                    }
                    *out += ">\n";
                    for pick in picks {
                        let _ = writeln!(out, "      <m:multi pindices=\"{}\"/>", words(pick));
                    }
                    *out += "    </m:multiproperties>\n";
                }
            }
        }
    }

    fn length(&self, out: &mut Vec<u8>, name: &str, value: f64) {
        out.push(b' ');
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(b"=\"");
        decimal(out, value / self.package.unit.size(), self.package.unit.decimals());
        out.push(b'"');
    }

    fn slices(&self, out: &mut Vec<u8>, number: usize, stack: &Stack) {
        out.extend_from_slice(format!("    <s:slicestack id=\"{}\"", self.stack(number)).as_bytes());
        self.length(out, "zbottom", stack.bottom);
        out.extend_from_slice(b">\n");
        for &other in &stack.others {
            let path = match &self.package.stacks[other].file {
                Some(name) if stack.file.as_ref() != Some(name) => format!(" slicepath=\"/{}\"", xml(name)),
                _ => String::new(),
            };
            let line = format!("      <s:sliceref slicestackid=\"{}\"{path}/>\n", self.stack(other));
            out.extend_from_slice(line.as_bytes());
        }
        for slice in &stack.slices {
            out.extend_from_slice(b"      <s:slice");
            self.length(out, "ztop", slice.top);
            out.extend_from_slice(b">\n");
            let outlines = || slice.outlines.iter().filter(|outline| outline.len() > 1);
            let is_closed = |outline: &[_]| outline.len() > 2 && outline.first() == outline.last();
            if outlines().next().is_some() {
                out.extend_from_slice(b"        <s:vertices>\n");
                for outline in outlines() {
                    for point in &outline[..outline.len() - usize::from(is_closed(outline))] {
                        out.extend_from_slice(b"          <s:vertex");
                        self.length(out, "x", point.x);
                        self.length(out, "y", point.y);
                        out.extend_from_slice(b"/>\n");
                    }
                }
                out.extend_from_slice(b"        </s:vertices>\n");
            }
            let mut start = 0;
            for outline in outlines() {
                let own = outline.len() - usize::from(is_closed(outline));
                out.extend_from_slice(format!("        <s:polygon startv=\"{start}\">\n").as_bytes());
                for i in 1..outline.len() {
                    out.extend_from_slice(format!("          <s:segment v2=\"{}\"/>\n", start + i % own).as_bytes());
                }
                out.extend_from_slice(b"        </s:polygon>\n");
                start += own;
            }
            out.extend_from_slice(b"      </s:slice>\n");
        }
        out.extend_from_slice(b"    </s:slicestack>\n");
    }

    fn thing(&self, out: &mut Vec<u8>, number: usize, object: &Thing) {
        let kind = match object.kind {
            Kind::Model => "model",
            Kind::Support => "support",
            Kind::SolidSupport => "solidsupport",
            Kind::Surface => "surface",
            Kind::Other => "other",
        };
        let mut head =
            format!("    <object id=\"{}\" type=\"{kind}\" name=\"{}\"", self.object(number), xml(&object.name));
        if !object.number.is_empty() {
            let _ = write!(head, " partnumber=\"{}\"", xml(&object.number));
        }
        if let Some(Pick { group, entries: [entry, ..] }) = object.pick {
            let _ = write!(head, " pid=\"{}\" pindex=\"{entry}\"", self.group(group));
        }
        if let Some(stack) = object.stack {
            let _ = write!(head, " s:slicestackid=\"{}\"", self.stack(stack));
            if object.rough {
                head += " s:meshresolution=\"lowres\"";
            }
        }
        let _ = writeln!(head, "{}>", self.uuid(object.id.as_ref(), "object", number));
        out.extend_from_slice(head.as_bytes());
        match &object.content {
            Content::Parts(parts) => {
                let file = self.files.iter().position(|file| object.file.as_ref() == Some(file)).unwrap_or(0);
                let mut text = "      <components>\n".to_string();
                for (i, part) in parts.iter().enumerate() {
                    let (id, path) = (self.object(part.object), self.path(file, part.object));
                    let _ = write!(text, "        <component objectid=\"{id}\"{path}");
                    if let Some(place) = &part.place {
                        let _ = write!(text, " transform=\"{}\"", transform(place, self.package.unit));
                    }
                    let _ = writeln!(text, "{}/>", self.uuid(part.id.as_ref(), &format!("part of {number}"), i));
                }
                text += "      </components>\n";
                out.extend_from_slice(text.as_bytes());
            }
            Content::Mesh { points, triangles, picks, sets, lattice } => {
                self.mesh(out, points, triangles, picks);
                set_lines(out, "t:triangleset", "t:ref", sets);
                if let Some(lattice) = lattice {
                    self.lattice(out, lattice);
                }
                out.extend_from_slice(b"      </mesh>\n");
            }
        }
        out.extend_from_slice(b"    </object>\n");
    }

    fn mesh(&self, out: &mut Vec<u8>, points: &[Vec3], triangles: &[[u32; 3]], picks: &[Option<Pick>]) {
        out.extend_from_slice(b"      <mesh>\n        <vertices>\n");
        for p in points {
            out.extend_from_slice(b"          <vertex");
            self.length(out, "x", p.x);
            self.length(out, "y", p.y);
            self.length(out, "z", p.z);
            out.extend_from_slice(b"/>\n");
        }
        out.extend_from_slice(b"        </vertices>\n");
        if !triangles.is_empty() {
            out.extend_from_slice(b"        <triangles>\n");
        }
        let entry = |out: &mut Vec<u8>, name: &str, value: usize| {
            out.push(b' ');
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(b"=\"");
            count(out, value);
            out.push(b'"');
        };
        for (i, corners) in triangles.iter().enumerate() {
            out.extend_from_slice(b"          <triangle");
            for (name, corner) in ["v1", "v2", "v3"].into_iter().zip(corners) {
                entry(out, name, *corner as usize);
            }
            if let Some(Some(Pick { group, entries })) = picks.get(i) {
                entry(out, "pid", self.group(*group));
                entry(out, "p1", entries[0]);
                if entries[1] != entries[0] || entries[2] != entries[0] {
                    entry(out, "p2", entries[1]);
                    entry(out, "p3", entries[2]);
                }
            }
            out.extend_from_slice(b"/>\n");
        }
        if !triangles.is_empty() {
            out.extend_from_slice(b"        </triangles>\n");
        }
    }

    fn lattice(&self, out: &mut Vec<u8>, lattice: &Lattice) {
        // The format wants a radius for all beams, also when each has its own
        let first = lattice.beams.first().map_or(1.0, |beam| beam.radii[0]);
        let cap = lattice.beams.first().map_or(Cap::Ball, |beam| beam.caps[0]);
        out.extend_from_slice(b"        <b:beamlattice");
        self.length(out, "minlength", lattice.shortest);
        self.length(out, "radius", first);
        let mut head = format!(" cap=\"{}\"", cap_name(cap));
        if let Some(ball) = lattice.balls.first() {
            head += " b2:ballmode=\"mixed\"";
            out.extend_from_slice(head.as_bytes());
            head.clear();
            self.length(out, "b2:ballradius", ball.radius);
        }
        if let Some(clip) = lattice.clip {
            let (mode, other) = match clip {
                Clip::Inside(other) => ("inside", other),
                Clip::Outside(other) => ("outside", other),
            };
            let _ = write!(head, " clippingmode=\"{mode}\" clippingmesh=\"{}\"", self.object(other));
        }
        if let Some(shown) = lattice.shown {
            let _ = write!(head, " representationmesh=\"{}\"", self.object(shown));
        }
        if let Some(Pick { group, entries: [entry, ..] }) = lattice.pick {
            let _ = write!(head, " pid=\"{}\" pindex=\"{entry}\"", self.group(group));
        }
        out.extend_from_slice(head.as_bytes());
        out.extend_from_slice(b">\n          <b:beams>\n");
        for Beam { ends, radii, caps, pick } in &lattice.beams {
            out.extend_from_slice(format!("            <b:beam v1=\"{}\" v2=\"{}\"", ends[0], ends[1]).as_bytes());
            if radii[0] != first {
                self.length(out, "r1", radii[0]);
            }
            if radii[1] != radii[0] {
                self.length(out, "r2", radii[1]);
            }
            let mut more = String::new();
            for (name, own) in ["cap1", "cap2"].into_iter().zip(caps) {
                if *own != cap {
                    let _ = write!(more, " {name}=\"{}\"", cap_name(*own));
                }
            }
            if let Some(Pick { group, entries: [a, b, _] }) = pick {
                let _ = write!(more, " pid=\"{}\" p1=\"{a}\" p2=\"{b}\"", self.group(*group));
            }
            out.extend_from_slice(format!("{more}/>\n").as_bytes());
        }
        out.extend_from_slice(b"          </b:beams>\n");
        if !lattice.balls.is_empty() {
            out.extend_from_slice(b"          <b2:balls>\n");
            for ball in &lattice.balls {
                out.extend_from_slice(format!("            <b2:ball vindex=\"{}\"", ball.point).as_bytes());
                self.length(out, "r", ball.radius);
                if let Some(Pick { group, entries: [entry, ..] }) = ball.pick {
                    out.extend_from_slice(format!(" pid=\"{}\" p=\"{entry}\"", self.group(group)).as_bytes());
                }
                out.extend_from_slice(b"/>\n");
            }
            out.extend_from_slice(b"          </b2:balls>\n");
        }
        set_lines(out, "b:beamset", "b:ref", &lattice.sets);
        out.extend_from_slice(b"        </b:beamlattice>\n");
    }
}

/// Whether a list needs more than colours to say how its materials look.
fn shines(looks: &[crate::Look]) -> bool {
    looks.iter().any(|look| (look.metalness, look.roughness) != (0.0, 0.5))
}

fn cap_name(cap: Cap) -> &'static str {
    match cap {
        Cap::Ball => "sphere",
        Cap::Half => "hemisphere",
        Cap::Flat => "butt",
    }
}

fn set_lines(out: &mut Vec<u8>, name: &str, member: &str, sets: &[Set]) {
    if sets.is_empty() {
        return;
    }
    let mut text = format!("        <{name}s>\n");
    for set in sets {
        let _ = writeln!(text, "          <{name} name=\"{}\" identifier=\"{}\">", xml(&set.name), xml(&set.key));
        for number in &set.members {
            let _ = writeln!(text, "            <{member} index=\"{number}\"/>");
        }
        for number in &set.balls {
            let _ = writeln!(text, "            <b2:ballref index=\"{number}\"/>");
        }
        let _ = writeln!(text, "          </{name}>");
    }
    let _ = writeln!(text, "        </{name}s>");
    out.extend_from_slice(text.as_bytes());
}

/// The twelve numbers of a place: the axes with nine digits behind the first one of the largest, and the origin.
fn transform(place: &Matrix, unit: Unit) -> String {
    let Matrix { x, y, z, origin } = place;
    let mut text = super::axes(x, y, z);
    for value in [origin.x, origin.y, origin.z] {
        let _ = write!(text, " {}", trimmed(format!("{:.*}", unit.decimals(), value / unit.size())));
    }
    text
}
