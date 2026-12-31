// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Products, how they are put together, and colors.

use super::Reader;
use super::damage::{mend_tree, orphans, units_or_guess};
use super::extra::{Spot, Thing, Trace};
use super::shape::{self, BODIES, Found, SKINS};
use super::text::{Record, Value, reference};
use super::unit::Units;
use super::{bounded, curve, single};
use crate::Error;
use crate::exact::{Color, Instance, Model, Product};
use geom::Frame;
use num::{Matrix, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The colors of a style: of surfaces, and of curves and points.
type Style = [Option<Color>; 2];

/// Finds the colors of all records that have one.
pub fn colors(reader: &mut Reader) -> Result<(), Error> {
    let mut known: BTreeMap<u64, Style> = BTreeMap::new();
    for kind in ["STYLED_ITEM", "OVER_RIDING_STYLED_ITEM"] {
        for id in reader.file.all(kind) {
            if let Err(error) = styled(reader, id, &mut known) {
                reader.excuse(error, "color")?;
            }
        }
    }
    Ok(())
}

fn styled(reader: &mut Reader, id: u64, known: &mut BTreeMap<u64, Style>) -> Result<(), Error> {
    let record = reader.record(id)?;
    let part = &record.parts[0];
    for style in styles(part.list(1)?) {
        let [surface, line] = match known.get(&style) {
            Some(color) => color.clone(),
            None => {
                let color = color(reader, style)?;
                known.insert(style, color.clone());
                color
            }
        };
        if let Some(color) = surface {
            reader.colors.insert(part.reference(2)?, color);
        }
        if let Some(color) = line {
            reader.line_colors.insert(part.reference(2)?, color);
        }
    }
    Ok(())
}

/// Follows a style down to its colors.
fn color(reader: &mut Reader, style: u64) -> Result<Style, Error> {
    let mut found: Style = [None, None];
    let mut opacity = 1.0;
    let mut seen = BTreeSet::new();
    let mut waiting = vec![(style, 0)];
    while let Some((id, of)) = waiting.pop() {
        if !seen.insert((id, of)) {
            continue;
        }
        let record = reader.record(id)?;
        let part = &record.parts[0];
        let all = |list: &[Value], of: usize| styles(list).into_iter().map(move |id| (id, of)).collect::<Vec<_>>();
        match part.kind {
            "PRESENTATION_STYLE_ASSIGNMENT" | "PRESENTATION_STYLE_BY_CONTEXT" => waiting.extend(all(part.list(0)?, of)),
            "SURFACE_STYLE_USAGE" | "SURFACE_STYLE_RENDERING" | "FILL_AREA_STYLE_COLOUR" => {
                waiting.push((part.reference(1)?, of))
            }
            "SURFACE_SIDE_STYLE" | "FILL_AREA_STYLE" => waiting.extend(all(part.list(1)?, of)),
            "SURFACE_STYLE_FILL_AREA" => waiting.push((part.reference(0)?, of)),
            "SURFACE_STYLE_RENDERING_WITH_PROPERTIES" => {
                waiting.push((part.reference(1)?, of));
                waiting.extend(all(part.list(2)?, of));
            }
            "SURFACE_STYLE_TRANSPARENT" => opacity = 1.0 - part.number(0)?.clamp(0.0, 1.0),
            // Name, pattern or marker, width or size, color
            "CURVE_STYLE" | "POINT_STYLE" => waiting.extend(reference(part.value(3)).map(|id| (id, 1))),
            "COLOUR_RGB" if found[of].is_none() => {
                let one = |i: usize| part.number(i).map(|c| c.clamp(0.0, 1.0));
                found[of] = Some(Color { name: part.text(0)?, rgb: [one(1)?, one(2)?, one(3)?], opacity: 1.0 });
            }
            "DRAUGHTING_PRE_DEFINED_COLOUR" if found[of].is_none() => {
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
                found[of] = Some(Color { name, rgb, opacity: 1.0 });
            }
            _ => {}
        }
    }
    let [surface, line] = found;
    Ok([surface.map(|color| Color { opacity, ..color }), line])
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
        if let Err(error) = shows(reader, id, &mut shown) {
            reader.excuse(error, "shape of a part")?;
        }
    }
    let mut uses = uses(reader)?;
    for one in uses.values() {
        for product in [one.parent, one.child] {
            shown.entry(product).or_default();
        }
    }
    let mut free = places(reader, &mut uses, &shown)?;

    let index: BTreeMap<u64, usize> = shown.keys().enumerate().map(|(i, &id)| (id, i)).collect();
    let links = links(reader)?;
    let mut owner: BTreeMap<u64, usize> = BTreeMap::new();
    for (definition, representations) in &shown {
        for id in representations {
            owner.entry(*id).or_insert(index[definition]);
        }
    }
    let mut model = Model::default();
    let mut read = BTreeSet::new();
    let mut copies = Vec::new();
    for (&definition, representations) in &shown {
        let name = match product_name(reader, definition) {
            Ok(name) => name,
            Err(error) => {
                reader.excuse(error, "name of a part")?;
                String::new()
            }
        };
        let number = model.products.len();
        reader.found(definition, Spot { product: number, thing: Thing::Product });
        let mut product = Product { name, ..Product::default() };
        // A shape can be spread over several representations that are said to be the same
        let mut reached: BTreeSet<u64> = representations.iter().copied().collect();
        let mut waiting: Vec<u64> = representations.iter().rev().copied().collect();
        while let Some(id) = waiting.pop() {
            copies.extend(bodies(reader, id, number, &mut product, &mut read)?);
            for &other in links.get(&id).into_iter().flatten() {
                if !owner.get(&other).is_some_and(|own| shown.values().any(|v| v.contains(&other)) || *own == number)
                    && reached.insert(other)
                {
                    owner.insert(other, number);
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
    // Shapes in representations of their own, which a file may name without a product around them
    for id in homeless(reader, &owner, &read, shown.is_empty())? {
        let number = model.products.len();
        owner.insert(id, number);
        roots.insert(number);
        let own = reader.record(id).ok().and_then(|record| record.parts[0].text(0).ok());
        let mut product = Product { name: own.unwrap_or_default(), ..Product::default() };
        copies.extend(bodies(reader, id, number, &mut product, &mut read)?);
        model.products.push(product);
    }
    if reader.want.keep_going {
        orphans(reader, &mut model, &mut read)?;
    }
    copies.append(&mut free);
    // A shape that is copied by its representation is a product too, once for all of its copies
    let mut next = 0;
    while next < copies.len() {
        let Copy { name, shape, into, place } = copies[next].clone();
        next += 1;
        let parent = match into {
            Into::Product(parent) => parent,
            Into::Shape(shape) => match owner.get(&shape) {
                Some(parent) => *parent,
                None => {
                    reader.leave_out("place of a shape in one that belongs to no part");
                    continue;
                }
            },
        };
        let child = match owner.get(&shape) {
            Some(child) => *child,
            None => {
                let number = model.products.len();
                owner.insert(shape, number);
                let own = reader.record(shape).ok().and_then(|record| record.parts[0].text(0).ok());
                let own = own.unwrap_or_default();
                let mut product = Product { name: own, ..Product::default() };
                copies.extend(bodies(reader, shape, number, &mut product, &mut read)?);
                model.products.push(product);
                number
            }
        };
        if child == parent {
            reader.excuse(reader.file.error(shape, "this shape is a copy of itself"), "copy of a shape")?;
            continue;
        }
        roots.remove(&child);
        model.products[parent].parts.push(Instance { name, product: child, place });
    }
    model.roots = roots.into_iter().collect();
    if reader.want.keep_going {
        mend_tree(reader, &mut model);
    }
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

/// One SHAPE_DEFINITION_REPRESENTATION into the list of what shows which product.
fn shows(reader: &mut Reader, id: u64, shown: &mut BTreeMap<u64, Vec<u64>>) -> Result<(), Error> {
    let record = reader.record(id)?;
    let part = &record.parts[0];
    let shape = reader.record(part.reference(0)?)?;
    let Some(shape) = shape.part("PRODUCT_DEFINITION_SHAPE") else {
        return Ok(());
    };
    let definition = shape.reference(2)?;
    // It can also describe a detail of a product, or a use of it, which has no shape of its own
    if is_product(&reader.record(definition)?) {
        shown.entry(definition).or_default().push(part.reference(1)?);
    }
    Ok(())
}

/// A shape that is put into another one by its representation alone, not as a part.
#[derive(Clone)]
struct Copy {
    name: String,
    shape: u64,
    into: Into,
    place: Matrix,
}

/// Where a copy goes.
#[derive(Clone)]
enum Into {
    Product(usize),
    Shape(u64),
}

/// Representations with bodies that belong to no product. Without any product those with curves count, too.
fn homeless(
    reader: &mut Reader,
    owner: &BTreeMap<u64, usize>,
    read: &BTreeSet<u64>,
    all: bool,
) -> Result<Vec<u64>, Error> {
    let bodies: Vec<u64> = BODIES.iter().flat_map(|kind| reader.file.with(kind)).collect();
    if !all && bodies.iter().all(|id| read.contains(id)) {
        return Ok(Vec::new());
    }
    let mut copied = BTreeSet::new();
    for id in reader.file.with("REPRESENTATION_MAP") {
        match reader.record(id) {
            Ok(record) => copied.extend(record.part("REPRESENTATION_MAP").and_then(|part| reference(part.value(1)))),
            Err(error) => reader.excuse(error, "copy of a shape")?,
        }
    }
    // A representation of a detail names what the representation of its part holds
    for id in reader.file.all("SHAPE_DEFINITION_REPRESENTATION") {
        copied.extend(detail(reader, id));
    }
    let mut taken = BTreeSet::new();
    let mut result = Vec::new();
    for kind in SHAPES {
        for id in reader.file.with(kind) {
            if owner.contains_key(&id) || copied.contains(&id) || result.contains(&id) {
                continue;
            }
            let items = match reader.record(id).and_then(|record| items(&record)) {
                Ok(items) => items,
                Err(error) => {
                    reader.excuse(error, "shape that is not there")?;
                    continue;
                }
            };
            let new = |item: &&u64| bodies.contains(item) && !read.contains(item) && !taken.contains(*item);
            if all || items.iter().any(|item| new(&item)) {
                result.push(id);
                taken.extend(items);
            }
        }
    }
    Ok(result)
}

/// The representation of a SHAPE_DEFINITION_REPRESENTATION that shows a detail: its definition is a property.
fn detail(reader: &mut Reader, id: u64) -> Option<u64> {
    let record = reader.record(id).ok()?;
    let definition = reader.record(record.parts[0].reference(0).ok()?).ok()?;
    definition.part("PROPERTY_DEFINITION")?;
    record.parts[0].reference(1).ok()
}

/// Kinds of representation that hold shapes.
const SHAPES: [&str; 10] = [
    "ADVANCED_BREP_SHAPE_REPRESENTATION",
    "MANIFOLD_SURFACE_SHAPE_REPRESENTATION",
    "FACETED_BREP_SHAPE_REPRESENTATION",
    "SHAPE_REPRESENTATION",
    "GEOMETRICALLY_BOUNDED_SURFACE_SHAPE_REPRESENTATION",
    "GEOMETRICALLY_BOUNDED_WIREFRAME_SHAPE_REPRESENTATION",
    "EDGE_BASED_WIREFRAME_SHAPE_REPRESENTATION",
    "SHELL_BASED_WIREFRAME_SHAPE_REPRESENTATION",
    "NON_MANIFOLD_SURFACE_SHAPE_REPRESENTATION",
    "CONSTRUCTIVE_GEOMETRY_REPRESENTATION",
];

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
        let one = reader.record(id).and_then(|record| {
            let part = &record.parts[0];
            let (name, parent, child) = (named(part.text(1)?, part.text(0)?), part.reference(3)?, part.reference(4)?);
            Ok(Use { name, parent, child, place: None })
        });
        match one {
            Ok(one) => _ = result.insert(id, one),
            Err(error) => reader.excuse(error, "use of a part")?,
        }
    }
    Ok(result)
}

/// Finds where each use of a product lies. The answer holds the shapes that are put into others without such a use.
fn places(
    reader: &mut Reader,
    uses: &mut BTreeMap<u64, Use>,
    shown: &BTreeMap<u64, Vec<u64>>,
) -> Result<Vec<Copy>, Error> {
    let mut known: BTreeMap<u64, Units> = BTreeMap::new();
    let mut used = BTreeSet::new();
    for id in reader.file.all("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION") {
        if let Err(error) = place(reader, id, uses, shown, &mut used, &mut known) {
            reader.excuse(error, "place of a part")?;
        }
    }
    let mut free = Vec::new();
    for id in reader.file.with("REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION") {
        if used.contains(&id) {
            continue;
        }
        let moved = match move_of(reader, id, &mut known) {
            Ok(moved) => moved,
            Err(error) => {
                reader.excuse(error, "place of a part")?;
                continue;
            }
        };
        let Some((first, second, change)) = moved else { continue };
        let name = reader.record(id)?.parts[0].text(0).unwrap_or_default();
        // Some programs do name the use of the part, but not which place belongs to it
        let has = |id: u64| shown.iter().find(|(_, shapes)| shapes.contains(&id)).map(|(product, _)| *product);
        let own = uses
            .values_mut()
            .find(|one| one.place.is_none() && Some(one.child) == has(first) && Some(one.parent) == has(second));
        match own {
            Some(one) => one.place = Some(change.0),
            None => free.push(Copy { name, shape: first, into: Into::Shape(second), place: change.0 }),
        }
    }
    Ok(free)
}

/// The place of one use of a part (CONTEXT_DEPENDENT_SHAPE_REPRESENTATION).
fn place(
    reader: &mut Reader,
    id: u64,
    uses: &mut BTreeMap<u64, Use>,
    shown: &BTreeMap<u64, Vec<u64>>,
    used: &mut BTreeSet<u64>,
    known: &mut BTreeMap<u64, Units>,
) -> Result<(), Error> {
    let record = reader.record(id)?;
    let part = &record.parts[0];
    let relation = part.reference(0)?;
    used.insert(relation);
    let shape = reader.record(part.reference(1)?)?;
    let Some(one) = uses.get_mut(&shape.parts[0].reference(2)?) else {
        return Ok(());
    };
    let Some((first, second, change)) = move_of(reader, relation, known)? else { return Ok(()) };
    // Usually the first is the part and the second what it is put into. Some programs write it the other way round.
    let of_child = |id: &u64| shown[&one.child].contains(id);
    one.place = Some(if of_child(&second) && !of_child(&first) { change.back(reader, relation)? } else { change.0 });
    Ok(())
}

/// A move from one shape into another.
struct Move(Matrix);

impl Move {
    fn back(&self, reader: &Reader, id: u64) -> Result<Matrix, Error> {
        inverse(&self.0).ok_or_else(|| reader.file.error(id, "this place has no size"))
    }
}

/// The matrix that undoes another one.
pub fn inverse(m: &Matrix) -> Option<Matrix> {
    let size = m.determinant();
    if !size.is_normal() {
        return None;
    }
    let rows = [m.y.cross(m.z) / size, m.z.cross(m.x) / size, m.x.cross(m.y) / size];
    let column = |get: fn(Vec3) -> f64| Vec3::new(get(rows[0]), get(rows[1]), get(rows[2]));
    let turn = Matrix { x: column(|v| v.x), y: column(|v| v.y), z: column(|v| v.z), origin: Vec3::ZERO };
    Some(Matrix { origin: -turn.vector(m.origin), ..turn })
}

/// Two representations and the move that brings the first into the second. `None` where the record has no move.
fn move_of(reader: &mut Reader, id: u64, known: &mut BTreeMap<u64, Units>) -> Result<Option<(u64, u64, Move)>, Error> {
    let relation = reader.record(id)?;
    let Some(ends) = relation.part("REPRESENTATION_RELATIONSHIP") else {
        return Err(relation.error("this should be a REPRESENTATION_RELATIONSHIP"));
    };
    let (first, second) = (ends.reference(2)?, ends.reference(3)?);
    let Some(change) = relation.part("REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION") else {
        return Ok(None);
    };
    let at = change.reference(0)?;
    let change = reader.record(at)?;
    if change.parts.iter().any(|part| part.kind.starts_with("CARTESIAN_TRANSFORMATION_OPERATOR")) {
        let units = units_of(reader, second, known)?;
        return Ok(Some((first, second, Move(curve::operator(reader, at, &units)?))));
    }
    let Some(change) = change.part("ITEM_DEFINED_TRANSFORMATION") else {
        return Err(change.error(format!("places of the kind {} cannot be read", change.kind())));
    };
    let from = placement(reader, change.reference(2)?, first, known)?;
    let to = change.reference(3)?;
    if reader.record(to)?.parts.iter().any(|part| part.kind.starts_with("CARTESIAN_TRANSFORMATION_OPERATOR")) {
        let units = units_of(reader, second, known)?;
        let world = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
        let place = onto(&from, &world);
        return Ok(Some((first, second, Move(place.then(&curve::operator(reader, to, &units)?)))));
    }
    let to = placement(reader, to, second, known)?;
    Ok(Some((first, second, Move(onto(&from, &to)))))
}

/// `known` keeps the units of each representation: that of an assembly names all of its parts, and each of them asks.
fn units_of(reader: &mut Reader, representation: u64, known: &mut BTreeMap<u64, Units>) -> Result<Units, Error> {
    if let Some(units) = known.get(&representation) {
        return Ok(*units);
    }
    let context = context(&reader.record(representation)?);
    let units = units_or_guess(reader, context)?;
    known.insert(representation, units);
    Ok(units)
}

fn placement(
    reader: &mut Reader,
    id: u64,
    representation: u64,
    known: &mut BTreeMap<u64, Units>,
) -> Result<Frame, Error> {
    let units = units_of(reader, representation, known)?;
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
        let ends =
            reader.record(id).and_then(|record| Ok((record.parts[0].reference(2)?, record.parts[0].reference(3)?)));
        match ends {
            Ok((a, b)) => {
                result.entry(a).or_default().push(b);
                result.entry(b).or_default().push(a);
            }
            Err(error) => reader.excuse(error, "link between two shapes")?,
        }
    }
    Ok(result)
}

/// Reads what one representation holds into a product. The answer holds the shapes that are copied into it.
fn bodies(
    reader: &mut Reader,
    representation: u64,
    number: usize,
    product: &mut Product,
    read: &mut BTreeSet<u64>,
) -> Result<Vec<Copy>, Error> {
    if reader.file.is_outside(representation) {
        reader.leave_out("shape of a part that stands in another file");
        return Ok(Vec::new());
    }
    let record = match reader.record(representation) {
        Ok(record) => record,
        Err(error) => {
            reader.excuse(error, "shape that is not there")?;
            return Ok(Vec::new());
        }
    };
    let mut known = None;
    let mut here = BTreeSet::new();
    let mut copies = Vec::new();
    let list = match items(&record) {
        Ok(list) => list,
        Err(error) => {
            reader.excuse(error, "list of shapes")?;
            return Ok(Vec::new());
        }
    };
    for id in list {
        if !here.insert(id) {
            continue;
        }
        let item = match reader.record(id) {
            Ok(item) => item,
            Err(error) => {
                reader.excuse(error, "shape that is not there")?;
                continue;
            }
        };
        let is = |kinds: &[&str]| kinds.iter().any(|kind| item.part(kind).is_some());
        let is_body = is(&BODIES) || is(&SKINS);
        let is_copy = item.part("MAPPED_ITEM").is_some();
        if !(is_body || is_copy || single::is_single(&item) || bounded::is_bounded(&item)) {
            if item.part("AXIS2_PLACEMENT_3D").is_none() {
                reader.leave_out(item.kind());
            }
            continue;
        }
        let units = match known {
            Some(units) => units,
            None => {
                let units = units_or_guess(reader, context(&record))?;
                reader.accuracy = reader.accuracy.max(units.accuracy);
                *known.insert(units)
            }
        };
        let done = if is_body {
            shape::bodies(reader, id, &units)
                .map(|all| all.into_iter().for_each(|one| add(reader, id, number, product, one)))
        } else if is_copy {
            copy(reader, &item, number, &units).map(|one| copies.push(one))
        } else {
            single::read(reader, id, number, product, &units)
        };
        if let Err(error) = done {
            reader.excuse(error, &item.kind())?;
        }
        read.insert(id);
    }
    Ok(copies)
}

/// Puts a body into its product, and notes what its records became.
pub(super) fn add(reader: &mut Reader, id: u64, product: usize, into: &mut Product, found: Found) {
    let body = into.bodies.len();
    let spot = |thing: Thing| Spot { product, thing };
    reader.found(id, spot(Thing::Body(body)));
    for (face, id) in found.faces.iter().enumerate() {
        reader.found(*id, spot(Thing::Face(body, face as u32)));
    }
    for (id, edge) in &found.edges {
        reader.found(*id, spot(Thing::Edge(body, *edge)));
    }
    for (id, corner) in &found.corners {
        reader.found(*id, spot(Thing::Corner(body, *corner)));
    }
    let placed = |trace: Trace| {
        let Thing::Face(_, face) = trace.spot.thing else { return trace };
        Trace { spot: spot(Thing::Face(body, face)), ..trace }
    };
    reader.extra.traces.extend(found.traces.into_iter().map(placed));
    into.bodies.push(found.body);
}

/// A shape that stands in another one as a copy (MAPPED_ITEM).
fn copy(reader: &mut Reader, item: &Record, into: usize, units: &Units) -> Result<Copy, Error> {
    let part = item.part("MAPPED_ITEM").unwrap_or(&item.parts[0]);
    // As one of several kinds of the same record it has no name of its own
    let at = part.count() - 2;
    let name = if at > 0 { part.text(0)? } else { String::new() };
    let map = reader.record(part.reference(at)?)?;
    let Some(map) = map.part("REPRESENTATION_MAP") else {
        return Err(map.error("this should be a REPRESENTATION_MAP"));
    };
    let shape = map.reference(1)?;
    let from = placement(reader, map.reference(0)?, shape, &mut BTreeMap::new())?;
    let to = part.reference(at + 1)?;
    let place = if reader.record(to)?.part("AXIS2_PLACEMENT_3D").is_some() {
        onto(&from, &reader.frame(to, units)?)
    } else {
        let world = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
        onto(&from, &world).then(&curve::operator(reader, to, units)?)
    };
    Ok(Copy { name, shape, into: Into::Product(into), place })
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
