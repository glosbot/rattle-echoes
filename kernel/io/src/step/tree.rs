// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Products, how they are put together, and colors.

use super::Reader;
use super::shape::{self, BODIES};
use super::text::{Record, Value, reference};
use super::unit::{Units, units};
use crate::Error;
use crate::exact::{Color, Instance, Model, Product};
use geom::Frame;
use num::{Matrix, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The colors of all records that have one.
pub fn colors(reader: &mut Reader) -> Result<BTreeMap<u64, Color>, Error> {
    let mut result = BTreeMap::new();
    let mut known: BTreeMap<u64, Option<Color>> = BTreeMap::new();
    for kind in ["STYLED_ITEM", "OVER_RIDING_STYLED_ITEM"] {
        for id in reader.file.all(kind) {
            let record = reader.record(id)?;
            let part = &record.parts[0];
            for style in part.references(1)? {
                let color = match known.get(&style) {
                    Some(color) => color.clone(),
                    None => {
                        let color = color(reader, style)?;
                        known.insert(style, color.clone());
                        color
                    }
                };
                if let Some(color) = color {
                    result.insert(part.reference(2)?, color);
                }
            }
        }
    }
    Ok(result)
}

/// Follows a style down to its color. Styles of curves and points have none here.
fn color(reader: &mut Reader, style: u64) -> Result<Option<Color>, Error> {
    let mut found: Option<Color> = None;
    let mut opacity = 1.0;
    let mut seen = BTreeSet::new();
    let mut waiting = vec![style];
    while let Some(id) = waiting.pop() {
        if !seen.insert(id) {
            continue;
        }
        let record = reader.record(id)?;
        let part = &record.parts[0];
        match part.kind {
            "PRESENTATION_STYLE_ASSIGNMENT" | "PRESENTATION_STYLE_BY_CONTEXT" => waiting.extend(styles(part.list(0)?)),
            "SURFACE_STYLE_USAGE" | "SURFACE_STYLE_RENDERING" | "FILL_AREA_STYLE_COLOUR" => {
                waiting.push(part.reference(1)?)
            }
            "SURFACE_SIDE_STYLE" | "FILL_AREA_STYLE" => waiting.extend(styles(part.list(1)?)),
            "SURFACE_STYLE_FILL_AREA" => waiting.push(part.reference(0)?),
            "SURFACE_STYLE_RENDERING_WITH_PROPERTIES" => {
                waiting.push(part.reference(1)?);
                waiting.extend(styles(part.list(2)?));
            }
            "SURFACE_STYLE_TRANSPARENT" => opacity = 1.0 - part.number(0)?.clamp(0.0, 1.0),
            "COLOUR_RGB" if found.is_none() => {
                let one = |i: usize| part.number(i).map(|c| c.clamp(0.0, 1.0));
                found = Some(Color { name: part.text(0)?, rgb: [one(1)?, one(2)?, one(3)?], opacity: 1.0 });
            }
            "DRAUGHTING_PRE_DEFINED_COLOUR" if found.is_none() => {
                let name = part.text(0)?;
                let rgb = match name.as_str() {
                    "red" => [1.0, 0.0, 0.0],
                    "green" => [0.0, 1.0, 0.0],
                    "blue" => [0.0, 0.0, 1.0],
                    "yellow" => [1.0, 1.0, 0.0],
                    "magenta" => [1.0, 0.0, 1.0],
                    "cyan" => [0.0, 1.0, 1.0],
                    "black" => [0.0; 3],
                    "white" => [1.0; 3],
                    _ => return Err(part.error(format!("the color {name} is not known"))),
                };
                found = Some(Color { name, rgb, opacity: 1.0 });
            }
            _ => {}
        }
    }
    Ok(found.map(|color| Color { opacity, ..color }))
}

/// Styles that are references; the others say that there is none.
fn styles(list: &[Value]) -> Vec<u64> {
    list.iter().filter_map(reference).collect()
}

/// One use of a product in another one.
struct Use {
    name: String,
    parent: u64,
    child: u64,
    place: Option<Matrix>,
}

pub fn model(reader: &mut Reader) -> Result<Model, Error> {
    // Which representations show which product. Products are known by their PRODUCT_DEFINITION.
    let mut shown: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for id in reader.file.all("SHAPE_DEFINITION_REPRESENTATION") {
        let record = reader.record(id)?;
        let part = &record.parts[0];
        let shape = reader.record(part.reference(0)?)?;
        let Some(shape) = shape.part("PRODUCT_DEFINITION_SHAPE") else {
            continue;
        };
        let definition = shape.reference(2)?;
        // It can also describe a detail of a product, or a use of it, which has no shape of its own
        if is_product(&reader.record(definition)?) {
            shown.entry(definition).or_default().push(part.reference(1)?);
        }
    }
    let mut uses = uses(reader)?;
    for one in uses.values() {
        for product in [one.parent, one.child] {
            shown.entry(product).or_default();
        }
    }
    places(reader, &mut uses, &shown)?;

    let index: BTreeMap<u64, usize> = shown.keys().enumerate().map(|(i, &id)| (id, i)).collect();
    let links = links(reader)?;
    let owned: BTreeSet<u64> = shown.values().flatten().copied().collect();
    let mut model = Model::default();
    let mut read = BTreeSet::new();
    for (&definition, representations) in &shown {
        let mut product = Product { name: product_name(reader, definition)?, ..Product::default() };
        // A shape can be spread over several representations that are said to be the same
        let mut reached: BTreeSet<u64> = representations.iter().copied().collect();
        let mut waiting: Vec<u64> = representations.iter().rev().copied().collect();
        while let Some(id) = waiting.pop() {
            bodies(reader, id, &mut product, &mut read)?;
            for &other in links.get(&id).into_iter().flatten() {
                if !owned.contains(&other) && reached.insert(other) {
                    waiting.push(other);
                }
            }
        }
        model.products.push(product);
    }
    let mut roots: BTreeSet<usize> = (0..model.products.len()).collect();
    for one in uses.into_values() {
        let (parent, child) = (index[&one.parent], index[&one.child]);
        roots.remove(&child);
        if one.place.is_none() {
            reader.leave_out("place of a part, taken as unmoved");
        }
        let place = one.place.unwrap_or(Matrix::IDENTITY);
        model.products[parent].parts.push(Instance { name: one.name, product: child, place });
    }
    model.roots = roots.into_iter().collect();
    if has_circle(&model) {
        return Err(Error::new("the parts", "a product is inside itself"));
    }
    for kind in BODIES {
        for id in reader.file.all(kind) {
            if !read.contains(&id) {
                reader.leave_out(format!("{kind} that belongs to no product"));
            }
        }
    }
    Ok(model)
}

fn is_product(record: &Record) -> bool {
    record.parts.iter().any(|p| p.kind.starts_with("PRODUCT_DEFINITION") && !p.kind.starts_with("PRODUCT_DEFINITION_"))
        || record.part("PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS").is_some()
}

fn product_name(reader: &mut Reader, definition: u64) -> Result<String, Error> {
    let record = reader.record(definition)?;
    let formation = reader.record(record.parts[0].reference(2)?)?;
    let product = reader.record(formation.parts[0].reference(2)?)?;
    let Some(part) = product.part("PRODUCT") else {
        return Err(product.error("this should be a PRODUCT"));
    };
    Ok(named(part.text(1)?, part.text(0)?))
}

/// The name of something, or its identifier where it has none. One that only counts, as in "2" or " (2)", is no name.
fn named(name: String, id: String) -> String {
    let counts = id.chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | '(' | ')'));
    if name.is_empty() && !counts { id } else { name }
}

fn uses(reader: &mut Reader) -> Result<BTreeMap<u64, Use>, Error> {
    let mut result = BTreeMap::new();
    for id in reader.file.all("NEXT_ASSEMBLY_USAGE_OCCURRENCE") {
        let record = reader.record(id)?;
        let part = &record.parts[0];
        let (name, parent, child) = (named(part.text(1)?, part.text(0)?), part.reference(3)?, part.reference(4)?);
        result.insert(id, Use { name, parent, child, place: None });
    }
    Ok(result)
}

/// Finds where each use of a product lies.
fn places(reader: &mut Reader, uses: &mut BTreeMap<u64, Use>, shown: &BTreeMap<u64, Vec<u64>>) -> Result<(), Error> {
    let mut known: BTreeMap<u64, Units> = BTreeMap::new();
    for id in reader.file.all("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION") {
        let record = reader.record(id)?;
        let part = &record.parts[0];
        let shape = reader.record(part.reference(1)?)?;
        let Some(one) = uses.get_mut(&shape.parts[0].reference(2)?) else {
            continue;
        };
        let relation = reader.record(part.reference(0)?)?;
        let Some(ends) = relation.part("REPRESENTATION_RELATIONSHIP") else {
            return Err(relation.error("this should be a REPRESENTATION_RELATIONSHIP"));
        };
        let (first, second) = (ends.reference(2)?, ends.reference(3)?);
        let Some(change) = relation.part("REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION") else {
            continue;
        };
        let change = reader.record(change.reference(0)?)?;
        let Some(change) = change.part("ITEM_DEFINED_TRANSFORMATION") else {
            return Err(change.error(format!("places of the kind {} cannot be read", change.kind())));
        };
        let from = placement(reader, change.reference(2)?, first, &mut known)?;
        let to = placement(reader, change.reference(3)?, second, &mut known)?;
        // Usually the first is the part and the second what it is put into. Some programs write it the other way round.
        let other_way = shown[&one.child].contains(&second) && !shown[&one.child].contains(&first);
        one.place = Some(if other_way { onto(&to, &from) } else { onto(&from, &to) });
    }
    Ok(())
}

/// `known` keeps the units of each representation: that of an assembly names all of its parts, and each of them asks.
fn placement(
    reader: &mut Reader,
    id: u64,
    representation: u64,
    known: &mut BTreeMap<u64, Units>,
) -> Result<Frame, Error> {
    let units = match known.get(&representation) {
        Some(units) => *units,
        None => {
            let context = context(&reader.record(representation)?)?;
            let units = units(reader, context)?;
            known.insert(representation, units);
            units
        }
    };
    reader.frame(id, &units)
}

/// The move that brings one frame onto another.
fn onto(from: &Frame, to: &Frame) -> Matrix {
    let back = |v: Vec3| to.vector(Vec3::new(v.dot(from.x), v.dot(from.y), v.dot(from.z)));
    let turn = Matrix { x: back(Vec3::X), y: back(Vec3::Y), z: back(Vec3::Z), origin: Vec3::ZERO };
    Matrix { origin: to.origin - turn.vector(from.origin), ..turn }
}

/// The items and the context of a representation.
fn items(record: &Record) -> Result<Vec<u64>, Error> {
    let part = record.part("REPRESENTATION").unwrap_or(&record.parts[0]);
    Ok(part.list(1)?.iter().filter_map(reference).collect())
}

fn context(record: &Record) -> Result<u64, Error> {
    record.part("REPRESENTATION").unwrap_or(&record.parts[0]).reference(2)
}

/// Representations that are said to show the same in the same place.
fn links(reader: &mut Reader) -> Result<BTreeMap<u64, Vec<u64>>, Error> {
    let mut result: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for id in reader.file.all("SHAPE_REPRESENTATION_RELATIONSHIP") {
        let record = reader.record(id)?;
        let (a, b) = (record.parts[0].reference(2)?, record.parts[0].reference(3)?);
        result.entry(a).or_default().push(b);
        result.entry(b).or_default().push(a);
    }
    Ok(result)
}

/// Reads the bodies of one representation into a product.
fn bodies(
    reader: &mut Reader,
    representation: u64,
    product: &mut Product,
    read: &mut BTreeSet<u64>,
) -> Result<(), Error> {
    let record = reader.record(representation)?;
    let mut known = None;
    let mut here = BTreeSet::new();
    for id in items(&record)? {
        if !here.insert(id) {
            continue;
        }
        let item = reader.record(id)?;
        if BODIES.iter().any(|kind| item.part(kind).is_some()) {
            if known.is_none() {
                let units = units(reader, context(&record)?)?;
                reader.accuracy = reader.accuracy.max(units.accuracy);
                known = Some(units);
            }
            if let Some(units) = &known {
                product.bodies.extend(shape::bodies(reader, id, units)?);
            }
            read.insert(id);
        } else if item.part("AXIS2_PLACEMENT_3D").is_none() {
            reader.leave_out(item.kind());
        }
    }
    Ok(())
}

/// Whether a product is inside itself, directly or through others.
pub fn has_circle(model: &Model) -> bool {
    // Takes away products that hold no others, until none is left
    let mut holds: Vec<usize> = model.products.iter().map(|p| p.parts.len()).collect();
    let mut holders: Vec<Vec<usize>> = vec![Vec::new(); model.products.len()];
    for (i, product) in model.products.iter().enumerate() {
        for part in &product.parts {
            holders[part.product].push(i);
        }
    }
    let mut free: Vec<usize> = (0..holds.len()).filter(|&i| holds[i] == 0).collect();
    let mut taken = 0;
    while let Some(i) = free.pop() {
        taken += 1;
        for &holder in &holders[i] {
            holds[holder] -= 1;
            if holds[holder] == 0 {
                free.push(holder);
            }
        }
    }
    taken < model.products.len()
}
