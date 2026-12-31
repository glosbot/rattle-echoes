// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which entries stand for themselves, and the products and bodies that they make.

use super::Reader;
use super::curves::DEEP;
use super::file::Record;
use super::surfaces::is_surface;
use crate::Error;
use crate::brep::shared::stitch::{Group, stitch};
use crate::brep::shared::{FAR, Loose, Spot, Wire};
use crate::exact::{Body, Instance, Model, Product};
use num::{Matrix, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// So near to each other borders of two faces are one, in millimetres: what the file says, within these two.
const NEAR: [f64; 2] = [1e-3, 0.05];
/// No more places than this are looked at for loose curves.
const MOST: usize = 1_000_000;

/// A product that grows.
#[derive(Default)]
struct Growing {
    product: Product,
    loose: Loose,
    /// Faces that belong to no group.
    faces: Group,
    /// Those of the groups inside of the one that is read.
    groups: Vec<Group>,
}

/// The products and what is loose in the whole file, which has this name itself.
pub fn model(reader: &mut Reader, name: &str) -> Result<(Model, Loose), Error> {
    // The definitions of parts are products, the rest of the file is one more
    let mut used: BTreeSet<i64> = BTreeSet::new();
    let mut uses: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    let mut parts: Vec<i64> = Vec::new();
    let numbers: Vec<i64> = reader.file.entries.keys().copied().collect();
    for &number in &numbers {
        let kind = reader.file.entry(number)?.kind;
        if kind == 308 {
            parts.push(number);
        }
        if let Some(list) = pointers(kind) {
            // What is damaged is told when it is read as a shape
            if let Ok(record) = reader.record(number) {
                let list = list(&record);
                used.extend(list.iter().copied());
                uses.insert(number, list);
            }
        }
    }
    // What cannot be reached from any entry that stands alone uses itself, and would be missing without a word
    let mut reached: BTreeSet<i64> = BTreeSet::new();
    let mut waiting: Vec<i64> = numbers.iter().copied().filter(|number| !used.contains(number)).collect();
    while let Some(number) = waiting.pop() {
        if reached.insert(number) {
            waiting.extend(uses.get(&number).into_iter().flatten());
        }
    }
    if let Some(&number) = numbers.iter().find(|number| !reached.contains(number)) {
        return Err(reader.file.error(number, "it is a part of itself"));
    }
    let mut own: Vec<i64> = Vec::new();
    for &number in &numbers {
        let entry = reader.file.entry(number)?;
        if !used.contains(&number)
            && (!entry.is_part || matches!(entry.kind, 143 | 144 | 186 | 514))
            && !entry.is_aside
            && entry.kind != 308
        {
            own.push(number);
        } else if entry.is_aside && !entry.is_part && !used.contains(&number) {
            let kind = entry.kind;
            reader.leave_out(format!("type {kind} for a drawing"));
        } else if entry.is_part && !used.contains(&number) && (uses.contains_key(&number) || reader.is_curve(number)) {
            let kind = entry.kind;
            reader.leave_out(format!("type {kind} that says it belongs to another entry, but nothing uses it"));
        }
    }
    let index: BTreeMap<i64, usize> = parts.iter().enumerate().map(|(i, part)| (*part, i + 1)).collect();
    let mut products = vec![Growing::default()];
    products[0].product.name = name.into();
    for number in own {
        add(reader, &index, &mut products[0], number, &Matrix::IDENTITY, 0)?;
    }
    for &part in &parts {
        let mut growing = Growing::default();
        let record = reader.record(part)?;
        let wrong = |what: String| reader.file.error(part, what);
        let count = record.count(2).map_err(wrong)?;
        let members = (0..count).map(|i| record.whole(3 + i)).collect::<Result<Vec<_>, _>>().map_err(wrong)?;
        growing.product.name = record.text(1).unwrap_or_default();
        let place = reader.place(part)?;
        for member in members {
            add(reader, &index, &mut growing, member, &place, 0)?;
        }
        products.push(growing);
    }
    let mut model = Model { products: Vec::new(), roots: vec![0] };
    let mut loose = Vec::new();
    for mut growing in products {
        let faces = std::mem::take(&mut growing.faces);
        let bodies = sew(reader, vec![faces], false);
        growing.product.bodies.extend(bodies);
        loose.push(growing.loose);
        model.products.push(growing.product);
    }
    if crate::step::has_circle(&model) {
        return Err(Error::new("type 308", "a part is inside itself"));
    }
    let loose = spread(&model, loose)?;
    Ok((shorter(model), loose))
}

/// A root that is only a frame around a single part that stays where it is goes away, and so do parts that nobody uses.
fn shorter(mut model: Model) -> Model {
    if model.products[0].bodies.is_empty()
        && !model.products[0].parts.is_empty()
        && model.products[0].parts.iter().all(|part| part.place == Matrix::IDENTITY && part.name.is_empty())
    {
        let roots: Vec<usize> = model.products[0].parts.iter().map(|part| part.product).collect();
        let once: BTreeSet<usize> = roots.iter().copied().collect();
        if once.len() == roots.len() {
            model.roots = roots;
        }
    }
    let mut kept = vec![false; model.products.len()];
    let mut waiting = model.roots.clone();
    while let Some(number) = waiting.pop() {
        if !std::mem::replace(&mut kept[number], true) {
            waiting.extend(model.products[number].parts.iter().map(|part| part.product));
        }
    }
    if let [root] = model.roots[..]
        && model.products[root].bodies.is_empty()
        && model.products[root].parts.is_empty()
    {
        return Model::default();
    }
    let mut numbers = vec![0; kept.len()];
    let mut next = 0;
    for (number, kept) in numbers.iter_mut().zip(&kept) {
        *number = next;
        next += usize::from(*kept);
    }
    let mut keep = kept.iter();
    model.products.retain(|_| keep.next() == Some(&true));
    model
        .products
        .iter_mut()
        .flat_map(|product| &mut product.parts)
        .for_each(|part| part.product = numbers[part.product]);
    model.roots.iter_mut().for_each(|root| *root = numbers[*root]);
    model
}

/// Loose curves and points of all products at all their places.
fn spread(model: &Model, own: Vec<Loose>) -> Result<Loose, Error> {
    let mut result = Loose::default();
    if own.iter().all(|loose| *loose == Loose::default()) {
        return Ok(result);
    }
    let mut waiting = vec![(0, Matrix::IDENTITY)];
    let mut steps = 0;
    while let Some((number, place)) = waiting.pop() {
        steps += 1 + own[number].wires.len() + own[number].spots.len() + model.products[number].parts.len();
        if steps > MOST {
            return Err(Error::new("type 408", "loose curves in more places than can be read"));
        }
        for wire in &own[number].wires {
            let mut wire = wire.clone();
            for curve in &mut wire.curves {
                *curve = curve.moved(&place).ok_or_else(|| Error::new("type 408", "a curve that is stretched"))?;
            }
            result.wires.push(wire);
        }
        result.spots.extend(own[number].spots.iter().map(|spot| Spot { at: place.point(spot.at), ..spot.clone() }));
        waiting.extend(model.products[number].parts.iter().rev().map(|part| (part.product, part.place.then(&place))));
    }
    Ok(result)
}

/// The bodies that groups of faces make.
fn sew(reader: &mut Reader, mut groups: Vec<Group>, is_one: bool) -> Vec<Body> {
    groups.retain(|group| !group.patches.is_empty());
    if groups.is_empty() {
        return Vec::new();
    }
    reader.sewed = true;
    let limit = (reader.accuracy * reader.size).clamp(NEAR[0], NEAR[1]);
    let (bodies, notes) = stitch(groups, limit, is_one);
    reader.repairs.extend(notes.into_iter().map(|note| Error::new("sewing the faces", note)));
    bodies
}

/// Adds what an entry stands for to a product.
fn add(
    reader: &mut Reader,
    parts: &BTreeMap<i64, usize>,
    growing: &mut Growing,
    number: i64,
    outer: &Matrix,
    depth: usize,
) -> Result<(), Error> {
    if depth > DEEP {
        return Err(reader.file.error(number, "groups inside of groups without an end"));
    }
    let entry = reader.file.entry(number)?;
    let (kind, form) = (entry.kind, entry.form);
    let whole = outer.then(&reader.whole());
    match kind {
        186 | 514 => growing.product.bodies.push(reader.solid(number, &whole)?),
        143 | 144 => growing.faces.patches.push(reader.face(number, &whole)?),
        108 if reader.record(number)?.whole(4).is_ok_and(|border| border != 0) => {
            growing.faces.patches.push(reader.face(number, &whole)?);
        }
        114 | 118 | 120 | 122 | 128 | 140 | 196 | 198 => growing.faces.patches.push(reader.face(number, &whole)?),
        150..=168 | 180 | 184 | 430 => {
            let bodies = reader.built(number, &whole, 0)?;
            growing.product.bodies.extend(bodies);
        }
        402 if matches!(form, 1 | 7 | 14 | 15) => {
            let record = reader.record(number)?;
            let wrong = |what: String| reader.file.error(number, what);
            let count = record.count(0).map_err(wrong)?;
            let members = (0..count).map(|i| record.whole(1 + i)).collect::<Result<Vec<_>, _>>().map_err(wrong)?;
            let place = reader.place(number)?.then(outer);
            let before = std::mem::take(&mut growing.faces);
            for member in members {
                add(reader, parts, growing, member, &place, depth + 1)?;
            }
            // The faces of a group are sewn to each other and to no others. A hollow is in many files a group beside the
            // one with the outer skin, both in one around them
            let faces = std::mem::replace(&mut growing.faces, before);
            growing.groups.push(Group { name: reader.name(number), ..faces });
            if depth == 0 {
                let groups = std::mem::take(&mut growing.groups);
                growing.product.bodies.extend(sew(reader, groups, true));
            }
        }
        408 => {
            let (product, place) = reader.instance(parts, number)?;
            let place = place.then(outer);
            let name = reader.name(number);
            growing.product.parts.push(Instance { name, product, place: reader.metric(place) });
        }
        412 | 414 => {
            for (product, place) in reader.row(parts, number)? {
                let place = reader.metric(place.then(outer));
                growing.product.parts.push(Instance { name: String::new(), product, place });
            }
        }
        // What only belongs to others, and what is said about them
        124 | 314 | 406 | 304 | 310 | 410 | 404 | 0 | 123 | 502 | 504 | 508 | 510 => {}
        _ if reader.is_curve(number) => {
            let mut curves = Vec::new();
            for piece in reader.curve(number, &whole)? {
                let [a, b] = piece.ends();
                if piece.from == piece.to || (a - b).length() == 0.0 && piece.wave.range().is_none() {
                    continue;
                }
                let curve = piece.segment().map_err(|what| reader.file.error(number, what))?;
                curve.check().map_err(|what| reader.file.error(number, what))?;
                curves.push(curve);
            }
            if curves.iter().any(|curve| !(curve.start_point().length() < FAR && curve.end_point().length() < FAR)) {
                return Err(reader.file.error(number, "this curve is too far away"));
            }
            if curves.is_empty() {
                reader.leave_out(format!("type {kind} without a length"));
            } else {
                let (name, color) = (reader.name(number), reader.color(number)?);
                growing.loose.wires.push(Wire { name, color, curves });
            }
        }
        _ => match reader.points(number, &whole) {
            Ok(Some(points)) => {
                if points.iter().any(|p| !(p.length() < FAR)) {
                    return Err(reader.file.error(number, "this point is too far away"));
                }
                let (name, color) = (reader.name(number), reader.color(number)?);
                let spot = |at: Vec3| Spot { name: name.clone(), color: color.clone(), at };
                growing.loose.spots.extend(points.into_iter().map(spot));
            }
            Err(error) if matches!(kind, 106 | 116) => return Err(error),
            _ if is_surface(kind) => reader.leave_out(format!("type {kind} without a border")),
            _ => reader.leave_out(format!("type {kind}")),
        },
    }
    Ok(())
}

impl Reader<'_> {
    /// A place in the units of the file as one in millimetres.
    fn metric(&self, place: Matrix) -> Matrix {
        Matrix { origin: place.origin * self.size, ..place }
    }

    /// A part at a place (408): the number of its product, and where it goes, in the units of the file.
    fn instance(&mut self, parts: &BTreeMap<i64, usize>, number: i64) -> Result<(usize, Matrix), Error> {
        let record = self.record(number)?;
        let wrong = |what: String| self.file.error(number, what);
        let product = *parts.get(&record.whole(0).map_err(wrong)?).ok_or_else(|| wrong("it has no part".into()))?;
        let origin = record.point(1).map_err(wrong)?;
        let scale = match record.number(4) {
            Ok(scale) if scale != 0.0 => scale,
            _ => 1.0,
        };
        if scale < 0.0 || !(origin.length() * self.size < FAR) {
            return Err(wrong("a place that cannot be one".into()));
        }
        let own = Matrix { x: Vec3::X * scale, y: Vec3::Y * scale, z: Vec3::Z * scale, origin };
        Ok((product, own.then(&self.place(number)?)))
    }

    /// The same part in rows (412) or around a circle (414).
    fn row(&mut self, parts: &BTreeMap<i64, usize>, number: i64) -> Result<Vec<(usize, Matrix)>, Error> {
        let record = self.record(number)?;
        let place = self.place(number)?;
        let base = record.whole(0).map_err(|what| self.file.error(number, what))?;
        if self.file.entry(base)?.kind != 408 {
            self.leave_out(format!("type {} of something that is no part", record.kind));
            return Ok(Vec::new());
        }
        let (product, own) = self.instance(parts, base)?;
        let wrong = |what: String| self.file.error(number, what);
        let whole = |i: usize| record.whole(i).map_err(wrong);
        let part = |i: usize| record.number(i).map_err(wrong);
        // How many there are, and the list of those that are meant or left out
        let (count, list) =
            if record.kind == 412 { (whole(5)?.checked_mul(whole(6)?), 10) } else { (Some(whole(1)?), 8) };
        let Some(count) = count.filter(|count| (0..=100_000).contains(count)) else {
            return Err(wrong("a number of places that cannot be one".into()));
        };
        let named = record.count(list).map_err(wrong)?;
        let is_left_out = whole(list + 1).unwrap_or(0) != 0;
        let named = (0..named).map(|i| whole(list + 2 + i)).collect::<Result<BTreeSet<_>, _>>()?;
        let mut result = Vec::new();
        for i in 0..count {
            if !named.is_empty() && named.contains(&(i + 1)) == is_left_out {
                continue;
            }
            let there = if record.kind == 412 {
                let scale = if part(1)? == 0.0 { 1.0 } else { part(1)? };
                let columns = whole(5)?;
                let (sin, cos) = part(9)?.sin_cos();
                let (x, y) = ((i % columns) as f64 * part(7)?, (i / columns) as f64 * part(8)?);
                let origin = record.point(2).map_err(wrong)? + Vec3::new(x * cos - y * sin, x * sin + y * cos, 0.0);
                Matrix { x: Vec3::X * scale, y: Vec3::Y * scale, z: Vec3::Z * scale, origin }
            } else {
                let angle = part(6)? + i as f64 * part(7)?;
                let origin = record.point(2).map_err(wrong)? + Vec3::new(angle.cos(), angle.sin(), 0.0) * part(5)?;
                Matrix { origin, ..Matrix::IDENTITY }
            };
            result.push((product, own.then(&there).then(&place)));
        }
        Ok(result)
    }
}

type List = fn(&Record) -> Vec<i64>;

/// How the entries are found that an entry of this type uses, so that they do not stand for themselves.
fn pointers(kind: i64) -> Option<List> {
    fn at(record: &Record, places: impl IntoIterator<Item = usize>) -> Vec<i64> {
        places.into_iter().filter_map(|i| record.whole(i).ok().map(i64::abs)).collect()
    }
    fn count(record: &Record, at: usize) -> usize {
        record.count(at).unwrap_or(0)
    }
    Some(match kind {
        102 | 402 => |r| at(r, 1..=count(r, 0)),
        // Operations have small numbers, which are no entries that matter, and shapes negative ones
        180 => |r| (1..=count(r, 0)).filter_map(|i| r.whole(i).ok().filter(|n| *n < 0).map(i64::abs)).collect(),
        184 => |r| at(r, 1..=2 * count(r, 0)),
        108 => |r| at(r, [4]),
        118 | 120 => |r| at(r, [0, 1]),
        122 | 162 | 164 | 182 | 408 | 412 | 414 | 430 => |r| at(r, [0]),
        130 => |r| at(r, [0, 2]),
        140 => |r| at(r, [4]),
        141 => |r| {
            let mut result = at(r, [2]);
            let mut place = 4;
            for _ in 0..count(r, 3) {
                let more = count(r, place + 2);
                result.extend(at(r, [place]));
                result.extend(at(r, place + 3..place + 3 + more));
                place += 3 + more;
            }
            result
        },
        142 => |r| at(r, [1, 2, 3]),
        143 => |r| at(r, [1].into_iter().chain(3..3 + count(r, 2))),
        144 => |r| at(r, [0].into_iter().chain(3..4 + count(r, 2))),
        186 => |r| at(r, [0].into_iter().chain((0..count(r, 2)).map(|i| 3 + 2 * i))),
        190 | 192 | 194 | 196 | 198 => |r| at(r, if r.kind == 196 { 0..1 } else { 0..2 }),
        308 => |r| at(r, 3..3 + count(r, 2)),
        504 => |r| at(r, (0..count(r, 0)).flat_map(|i| [1 + 5 * i, 2 + 5 * i, 4 + 5 * i])),
        508 => |r| {
            let (mut result, mut place) = (Vec::new(), 1);
            for _ in 0..count(r, 0) {
                let more = count(r, place + 4);
                result.extend(at(r, [place + 1].into_iter().chain((0..more).map(|i| place + 6 + 2 * i))));
                place += 5 + 2 * more;
            }
            result
        },
        510 => |r| at(r, [0].into_iter().chain(3..3 + count(r, 1))),
        514 => |r| at(r, (0..count(r, 0)).map(|i| 1 + 2 * i)),
        _ => return None,
    })
}
