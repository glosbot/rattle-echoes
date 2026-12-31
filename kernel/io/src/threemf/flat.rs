// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Between packages and plain models.

use super::package::{Blend, Content, Group, Kind, Package, Pick, Placed, Thing, Wrap};
use crate::model::{MOST_PLACES, Placed as Standing};
use crate::{Error, Look, Model, Picture, Triangles, Unit};
use num::Matrix;
use std::collections::BTreeMap;

/// What a corner of a triangle looks like.
#[derive(Clone, Copy, Default)]
struct Seen {
    /// The number of a material, where the look is that and nothing more.
    base: Option<(usize, usize)>,
    /// All colours over each other.
    colour: [u8; 4],
    /// The number of a picture, and the place on it.
    place: Option<(usize, [f32; 2])>,
}

impl Package {
    /// The triangles of everything that is to be made, each body once and with all its places.
    ///
    /// Materials become looks, single colours and mixtures the colours of the corners. Supports are left out. Beams and
    /// balls are shown by the triangles that the file has for them, otherwise beams become lines; `left_out` says so.
    pub fn model(&self) -> Result<Model, Error> {
        self.check()?;
        let mut model = Model { left_out: self.left_out.clone(), ..Model::default() };
        for (name, text) in &self.facts {
            match name.as_str() {
                "Title" => model.name.clone_from(text),
                "Application" => model.program.clone_from(text),
                _ => model.facts.push((name.clone(), text.clone())),
            }
        }
        let mut looks = Looks { base: BTreeMap::new(), pictures: BTreeMap::new() };
        for (number, group) in self.groups.iter().enumerate() {
            if let Group::Base(materials) = group {
                for (entry, look) in materials.iter().enumerate() {
                    looks.base.insert((number, entry), model.looks.len());
                    model.looks.push(look.clone());
                }
            }
        }
        for (number, picture) in self.pictures.iter().enumerate() {
            looks.pictures.insert(number, model.looks.len());
            let look = model.looks.len();
            model.pictures.push(Picture { look, name: picture.name.clone(), data: picture.data.clone() });
            model.looks.push(Look::plain(&picture.name, [255; 4]));
        }
        let mut parts: Vec<Option<usize>> = vec![None; self.objects.len()];
        // The last one is worked on first, so they lie the other way round
        let mut left: Vec<(usize, Matrix)> =
            self.items.iter().rev().map(|item| (item.object, item.place.unwrap_or(Matrix::IDENTITY))).collect();
        while let Some((number, place)) = left.pop() {
            let object = &self.objects[number];
            if matches!(object.kind, Kind::Support | Kind::SolidSupport) {
                model.leave_out(format!("the support \"{}\"", object.name));
                continue;
            }
            match &object.content {
                Content::Parts(uses) => {
                    let inner = |place: &Option<Matrix>| place.unwrap_or(Matrix::IDENTITY);
                    left.extend(uses.iter().rev().map(|one| (one.object, inner(&one.place).then(&place))));
                }
                Content::Mesh { .. } => {
                    let part = match parts[number] {
                        Some(part) => part,
                        None => {
                            let part = self.triangles(object, &looks, &mut model);
                            model.parts.push(part);
                            *parts[number].insert(model.parts.len() - 1)
                        }
                    };
                    let place = (place != Matrix::IDENTITY).then_some(place);
                    model.items.push(Standing { name: object.name.clone(), part, place });
                }
            }
            if left.len() + model.items.len() > MOST_PLACES {
                return Err(Error::new("the package", "its objects stand at more than a million places"));
            }
        }
        // Objects without anything in them, and those that only say how others are cut
        let filled = |part: &Triangles| !part.triangles.is_empty() || !part.lines.is_empty();
        model.items.retain(|item| filled(&model.parts[item.part]));
        if model.items.is_empty() {
            return Err(Error::new("the package", "it has no triangles that are to be made"));
        }
        // Large numbers can make places without an end
        if !model.items.is_empty() {
            model.check()?;
        }
        Ok(model)
    }

    fn triangles(&self, object: &Thing, looks: &Looks, model: &mut Model) -> Triangles {
        let mut part = Triangles { name: object.name.clone(), ..Triangles::default() };
        let Content::Mesh { points, triangles, picks, lattice, .. } = &object.content else { return part };
        part.points.clone_from(points);
        part.triangles.clone_from(triangles);
        let own = object.pick.map(|pick| self.seen(pick.group, pick.entries[0]));
        let material =
            |seen: Option<Seen>| seen.and_then(|seen| seen.base).and_then(|base| looks.base.get(&base)).copied();
        part.look = material(own);
        let seen_of = |i: usize| -> [Option<Seen>; 3] {
            match picks.get(i).copied().flatten() {
                Some(Pick { group, entries }) => entries.map(|entry| Some(self.seen(group, entry))),
                None => [own; 3],
            }
        };
        let (mut coloured, mut placed) = (false, false);
        for group in picks.iter().flatten().map(|pick| pick.group).chain(object.pick.map(|pick| pick.group)) {
            match &self.groups[group] {
                Group::Base(_) => {}
                Group::Colours(_) | Group::Mixed { .. } => coloured = true,
                Group::Places { .. } => placed = true,
                Group::Several { layers, .. } => {
                    coloured = true;
                    placed |= layers.iter().any(|&layer| matches!(self.groups[layer], Group::Places { .. }));
                }
            }
        }
        for i in 0..triangles.len() {
            let seen = seen_of(i);
            if !picks.is_empty() || placed {
                let picture = seen[0].and_then(|seen| seen.place).and_then(|(picture, _)| looks.pictures.get(&picture));
                let look = picture.copied().or_else(|| material(seen[0]));
                part.looks.push(look.map(|look| look as u32));
            }
            if coloured {
                part.colours.push(seen.map(|seen| seen.map_or([255; 4], |seen| seen.colour)));
            }
            if placed {
                part.places.push(seen.map(|seen| seen.and_then(|seen| seen.place).map_or([0.0; 2], |place| place.1)));
            }
        }
        if let Some(lattice) = lattice {
            if let Some(shown) = lattice.shown
                && let Content::Mesh { points, triangles, .. } = &self.objects[shown].content
            {
                let before = part.points.len() as u32;
                part.points.extend_from_slice(points);
                part.triangles.extend(triangles.iter().map(|corners| corners.map(|corner| corner + before)));
                // They have no colours of their own
                let count = part.triangles.len();
                if !part.looks.is_empty() {
                    part.looks.resize(count, part.look.map(|look| look as u32));
                }
                if !part.colours.is_empty() {
                    part.colours.resize(count, [own.map_or([255; 4], |own| own.colour); 3]);
                }
                if !part.places.is_empty() {
                    part.places.resize(count, [[0.0; 2]; 3]);
                }
            } else {
                part.lines = lattice.beams.iter().map(|beam| beam.ends.to_vec()).collect();
                let (beams, balls) = (lattice.beams.len(), lattice.balls.len());
                model.leave_out(format!("the thickness of {beams} beams and {balls} balls of \"{}\"", object.name));
            }
        }
        let empty = crate::model::settled(&mut part);
        model.left_out_empty(empty);
        part
    }

    /// What an entry of a group looks like.
    fn seen(&self, group: usize, entry: usize) -> Seen {
        match &self.groups[group] {
            Group::Base(looks) => Seen { base: Some((group, entry)), colour: looks[entry].bytes(), place: None },
            Group::Colours(colours) => Seen { colour: colours[entry], ..Seen::default() },
            Group::Places { picture, places } => {
                let place = places[entry].map(|part| part as f32);
                Seen { colour: [255; 4], place: Some((*picture, place)), base: None }
            }
            Group::Mixed { base, materials, parts } => {
                let Group::Base(looks) = &self.groups[*base] else { return Seen::default() };
                // Parts that do not add up to one are taken as they are to each other
                let sum: f64 = parts[entry].iter().sum();
                let mut colour = [0.0; 4];
                for (&material, part) in materials.iter().zip(&parts[entry]) {
                    let share = if sum > 0.0 { part / sum } else { 0.0 };
                    for (sum, byte) in colour.iter_mut().zip(looks[material].bytes()) {
                        *sum += share * f64::from(byte);
                    }
                }
                Seen { colour: colour.map(|part| part.round() as u8), ..Seen::default() }
            }
            Group::Several { layers, blends, picks } => {
                let mut all = Seen::default();
                for (i, &layer) in layers.iter().enumerate() {
                    let next = self.seen(layer, picks[entry].get(i).copied().unwrap_or(0));
                    all.place = next.place.or(all.place);
                    all.colour = match i.checked_sub(1).map(|i| blends.get(i).copied().unwrap_or_default()) {
                        None => next.colour,
                        // The picture lies over the colours when it is shown
                        Some(_) if next.place.is_some() => all.colour,
                        Some(blend) => over(all.colour, next.colour, blend),
                    };
                }
                all
            }
        }
    }

    /// A package of plain triangles: a list of materials for the looks, and lists for the colours and the places on
    /// pictures. Normals and lines are left out, which the format does not know.
    ///
    /// An error when a place mirrors a part, because the format has no such places.
    pub fn of(model: &Model, unit: Unit) -> Result<Package, Error> {
        model.check()?;
        let facts = [("Title", &model.name), ("Application", &model.program)];
        let facts = facts.into_iter().map(|(name, text)| (name.to_string(), text.clone()));
        let mut package =
            Package { unit, facts: facts.chain(model.facts.iter().cloned()).collect(), ..Package::default() };
        package.facts.retain(|(_, text)| !text.is_empty());
        if !model.looks.is_empty() {
            package.groups.push(Group::Base(model.looks.clone()));
        }
        let mut pictures: BTreeMap<usize, usize> = BTreeMap::new();
        for picture in model.pictures.iter().filter(|picture| !picture.data.is_empty()) {
            let extension = if picture.data.starts_with(b"\xff\xd8") { "jpg" } else { "png" };
            pictures.insert(picture.look, package.pictures.len());
            let name = format!("3D/Textures/picture{}.{extension}", package.pictures.len() + 1);
            package.pictures.push(Wrap { name, data: picture.data.clone(), ..Wrap::default() });
        }
        for part in &model.parts {
            let whole = |look: usize| Pick { group: 0, entries: [look; 3] };
            let mut picks: Vec<Option<Pick>> =
                part.looks.iter().map(|look| look.map(|look| whole(look as usize))).collect();
            if !part.colours.is_empty() {
                let mut list = List::default();
                let group = package.groups.len();
                picks = part.colours.iter().map(|c| Some(Pick { group, entries: c.map(|c| list.entry(c)) })).collect();
                package.groups.push(Group::Colours(list.entries));
            } else if !part.places.is_empty() {
                // One list of places for each picture
                let mut lists: BTreeMap<usize, List<[u32; 2]>> = BTreeMap::new();
                let before = package.groups.len();
                let used: Vec<usize> = pictures.values().copied().collect();
                picks.resize(part.triangles.len(), None);
                for (i, pick) in picks.iter_mut().enumerate() {
                    let Some(&picture) = part.look_at(i).and_then(|look| pictures.get(&look)) else { continue };
                    let list = lists.entry(picture).or_default();
                    let entries = part.places[i].map(|place| list.entry(place.map(f32::to_bits)));
                    // The number of the picture for now
                    *pick = Some(Pick { group: before + used.iter().take_while(|&&p| p != picture).count(), entries });
                }
                for picture in used {
                    let entries = lists.remove(&picture).unwrap_or_default().entries;
                    let places =
                        entries.into_iter().map(|place| place.map(|part| f64::from(f32::from_bits(part)))).collect();
                    package.groups.push(Group::Places { picture, places });
                }
            }
            let closed = !part.triangles.is_empty() && part.mesh().check().is_ok();
            package.objects.push(Thing {
                name: part.name.clone(),
                number: String::new(),
                kind: if closed { Kind::Model } else { Kind::Surface },
                pick: part.look.map(whole).or(picks
                    .iter()
                    .flatten()
                    .next()
                    .map(|p| Pick { entries: [p.entries[0]; 3], ..*p })),
                content: Content::Mesh {
                    points: part.points.clone(),
                    triangles: part.triangles.clone(),
                    picks,
                    sets: Vec::new(),
                    lattice: None,
                },
                id: None,
                file: None,
                stack: None,
                rough: false,
            });
        }
        // An empty list is none that the format allows
        package.drop_empty_groups();
        let places = model.items.iter();
        package.items =
            places.map(|item| Placed { object: item.part, place: item.place, ..Placed::default() }).collect();
        if let Some(item) = model.items.iter().find(|item| item.place.is_some_and(|place| place.determinant() < 0.0)) {
            return Err(Error::new(&item.name, "a 3MF file cannot mirror a body at its place"));
        }
        Ok(package)
    }

    fn drop_empty_groups(&mut self) {
        let mut numbers = Vec::new();
        let mut kept = 0;
        for group in &self.groups {
            numbers.push(kept);
            kept += usize::from(group.len() > 0);
        }
        self.groups.retain(|group| group.len() > 0);
        for object in &mut self.objects {
            let Content::Mesh { picks, .. } = &mut object.content else { continue };
            for pick in picks.iter_mut().flatten().chain(&mut object.pick) {
                pick.group = numbers[pick.group];
            }
        }
    }
}

/// Where the looks of a package stand in the model.
struct Looks {
    base: BTreeMap<(usize, usize), usize>,
    pictures: BTreeMap<usize, usize>,
}

/// Each value once, with its number.
struct List<T> {
    entries: Vec<T>,
    known: BTreeMap<T, usize>,
}

impl<T> Default for List<T> {
    fn default() -> List<T> {
        List { entries: Vec::new(), known: BTreeMap::new() }
    }
}

impl<T: Ord + Copy> List<T> {
    fn entry(&mut self, value: T) -> usize {
        *self.known.entry(value).or_insert_with(|| {
            self.entries.push(value);
            self.entries.len() - 1
        })
    }
}

/// A colour over another one.
fn over(below: [u8; 4], above: [u8; 4], blend: Blend) -> [u8; 4] {
    let part = |byte: u8| f64::from(byte) / 255.0;
    let byte = |part: f64| (part * 255.0).round() as u8;
    match blend {
        Blend::Multiply => std::array::from_fn(|i| byte(part(below[i]) * part(above[i]))),
        Blend::Mix => {
            let (low, high) = (part(below[3]), part(above[3]));
            let cover = high + low * (1.0 - high);
            let mix = |i: usize| {
                let sum = part(above[i]) * high + part(below[i]) * low * (1.0 - high);
                byte(if cover > 0.0 { sum / cover } else { 0.0 })
            };
            [mix(0), mix(1), mix(2), byte(cover)]
        }
    }
}
