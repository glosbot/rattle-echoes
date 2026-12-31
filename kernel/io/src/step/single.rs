// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves and points that belong to no body.

use super::curve::{self, CURVES, DEPTH};
use super::extra::{Shape, Single, Spot, Thing};
use super::text::{Record, reference};
use super::unit::Units;
use super::{Reader, bounded};
use crate::Error;
use crate::exact::{Color, Product};
use geom::{Curve, Segment};

/// Records that hold curves and points, each with the place of its list.
const SETS: [(&str, usize); 11] = [
    ("GEOMETRIC_CURVE_SET", 1),
    ("GEOMETRIC_SET", 1),
    ("EDGE_BASED_WIREFRAME_MODEL", 1),
    ("SHELL_BASED_WIREFRAME_MODEL", 1),
    ("CONNECTED_EDGE_SET", 1),
    ("WIRE_SHELL", 1),
    ("VERTEX_SHELL", 1),
    ("PATH", 1),
    ("OPEN_PATH", 1),
    ("EDGE_LOOP", 1),
    ("VERTEX_LOOP", 1),
];
/// Other kinds that `read` knows.
const OTHERS: [&str; 6] = ["CARTESIAN_POINT", "VERTEX_POINT", "EDGE_CURVE", "SUBEDGE", "ORIENTED_EDGE", "POLY_LOOP"];

/// Whether a record holds curves and points alone.
pub fn is_single(record: &Record) -> bool {
    let kinds = SETS.iter().map(|one| one.0).chain(OTHERS).chain(CURVES);
    kinds.into_iter().any(|kind| record.part(kind).is_some())
}

/// Reads such a record into a product: curves and points into the list of single things, pieces of surfaces as bodies.
pub fn read(reader: &mut Reader, id: u64, number: usize, into: &mut Product, units: &Units) -> Result<(), Error> {
    let mut waiting = vec![(id, 0, None::<Color>)];
    while let Some((id, depth, color)) = waiting.pop() {
        let record = reader.record(id)?;
        if depth > DEPTH {
            return Err(record.error("these records hold each other too often"));
        }
        let color = reader.line_colors.get(&id).cloned().or(color);
        if let Some((kind, at)) = SETS.iter().find(|one| record.part(one.0).is_some()) {
            let part = record.part(kind).unwrap_or(&record.parts[0]);
            let list = if let Some(one) = reference(part.value(*at)) { vec![one] } else { part.references(*at)? };
            waiting.extend(list.into_iter().rev().map(|id| (id, depth + 1, color.clone())));
            continue;
        }
        if bounded::is_bounded(&record) {
            let body = bounded::read(reader, id, units)?;
            let spot = Spot { product: number, thing: Thing::Body(into.bodies.len()) };
            reader.found(id, spot);
            into.bodies.push(body);
            continue;
        }
        let shape = shape(reader, &record, id, units)?;
        let Some(shape) = shape else {
            if record.part("AXIS2_PLACEMENT_3D").is_none() {
                reader.leave_out(record.kind());
            }
            continue;
        };
        let spot = Spot { product: number, thing: Thing::Single(reader.extra.singles.len()) };
        reader.found(id, spot);
        let own = record.part("REPRESENTATION_ITEM").unwrap_or(&record.parts[0]);
        let name = own.text(0).unwrap_or_default();
        reader.extra.singles.push(Single { product: number, name, color, shape });
    }
    Ok(())
}

/// One curve or point. `None` for what is neither.
fn shape(reader: &mut Reader, record: &Record, id: u64, units: &Units) -> Result<Option<Shape>, Error> {
    if record.part("CARTESIAN_POINT").is_some() {
        return Ok(Some(Shape::Point(reader.point(id, units)?)));
    }
    if let Some(part) = record.part("VERTEX_POINT") {
        return Ok(Some(Shape::Point(reader.point(part.reference(1)?, units)?)));
    }
    if let Some(part) = record.part("ORIENTED_EDGE") {
        let (own, forward) = (part.reference(3)?, part.flag(4)?);
        let inner = reader.record(own)?;
        if inner.part("ORIENTED_EDGE").is_some() {
            return Err(part.error("an ORIENTED_EDGE inside another one"));
        }
        let mut curve = edge(reader, &inner, units, 0)?;
        if !forward {
            curve = curve.reversed();
        }
        return Ok(Some(Shape::Curve(vec![curve])));
    }
    if record.part("EDGE_CURVE").is_some() || record.part("SUBEDGE").is_some() {
        return Ok(Some(Shape::Curve(vec![edge(reader, record, units, 0)?])));
    }
    if let Some(part) = record.part("POLY_LOOP") {
        let mut points = Vec::new();
        for id in part.references(1)? {
            points.push(reader.point(id, units)?);
        }
        points.extend(points.first().copied());
        let line = |ends: &[num::Vec3]| {
            let direction = (ends[1] - ends[0]).unit()?;
            let end = (ends[1] - ends[0]).length();
            Some(Segment { curve: Curve::Line { origin: ends[0], direction }, start: 0.0, end })
        };
        return Ok(Some(Shape::Curve(points.windows(2).filter_map(line).collect())));
    }
    if CURVES.iter().any(|kind| record.part(kind).is_some()) {
        return Ok(Some(Shape::Curve(curve::alone(reader, id, units, 0)?)));
    }
    Ok(None)
}

/// The piece of a curve between two corners.
fn edge(reader: &mut Reader, record: &Record, units: &Units, depth: usize) -> Result<Segment, Error> {
    let part = record.part("EDGE_CURVE").or(record.part("SUBEDGE"));
    let Some(part) = part else {
        return Err(record.error(format!("{} is not an edge that can be read", record.kind())));
    };
    let mut ends = [part.reference(1)?, part.reference(2)?];
    let round = ends[0] == ends[1];
    let mut at = [num::Vec3::ZERO; 2];
    for (end, at) in ends.iter_mut().zip(&mut at) {
        let corner = reader.record(*end)?;
        let Some(corner) = corner.part("VERTEX_POINT") else {
            return Err(corner.error("this should be a VERTEX_POINT"));
        };
        *at = reader.point(corner.reference(1)?, units)?;
    }
    if part.kind == "SUBEDGE" {
        let parent = reader.record(part.reference(3)?)?;
        if depth > DEPTH {
            return Err(part.error("edges are made from each other too often"));
        }
        let whole = edge(reader, &parent, units, depth + 1)?;
        let [start, end] = at.map(|p| whole.nearest(p));
        return Ok(Segment { start, end, ..whole });
    }
    let whole = curve::whole(reader, part.reference(3)?, units, 0)?;
    whole.between(at[0], at[1], part.flag(4)?, round).map_err(|text| part.error(text))
}
