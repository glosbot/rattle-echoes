// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads what is drawn beside the model: DRAUGHTING_CALLOUT and ANNOTATION_OCCURRENCE with their lines, exact curves or
//! tessellated ones. Letters and filled areas are counted in `Step::left_out`.

use super::super::Reader;
use super::super::curve::{self, CURVES};
use super::super::text::{Record, Value, reference};
use super::super::unit::{Units, units};
use super::read::{Links, all_references, own, records};
use super::{Note, Pmi};
use crate::Error;
use geom::{Curve, Segment};
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// The kinds of one drawn piece.
const OCCURRENCES: [&str; 6] = [
    "ANNOTATION_OCCURRENCE",
    "ANNOTATION_CURVE_OCCURRENCE",
    "TESSELLATED_ANNOTATION_OCCURRENCE",
    "ANNOTATION_TEXT_OCCURRENCE",
    "ANNOTATION_FILL_AREA_OCCURRENCE",
    "ANNOTATION_SYMBOL_OCCURRENCE",
];

/// Reads all notes. `numbers` names by their records the dimensions, tolerances and datums that are read.
pub(super) fn notes(
    reader: &mut Reader,
    links: &Links,
    numbers: &[BTreeMap<u64, usize>; 3],
    pmi: &mut Pmi,
) -> Result<(), Error> {
    let callouts = records(reader, &["DRAUGHTING_CALLOUT"]);
    let occurrences = records(reader, &OCCURRENCES);
    if callouts.is_empty() && occurrences.is_empty() {
        return Ok(());
    }
    let contexts = contexts(reader)?;
    // To what each one belongs
    let mut belongs: BTreeMap<u64, u64> = BTreeMap::new();
    for id in records(reader, &["DRAUGHTING_MODEL_ITEM_ASSOCIATION"]) {
        let done = (|| -> Result<(), Error> {
            let record = reader.record(id)?;
            let part = own(&record, "ITEM_IDENTIFIED_REPRESENTATION_USAGE");
            let part = if part.count() >= 5 { part } else { &record.parts[0] };
            let definition = part.reference(2)?;
            let mut items = Vec::new();
            all_references(part.value(4), &mut items);
            items.into_iter().for_each(|item| _ = belongs.insert(item, definition));
            Ok(())
        })();
        if let Err(error) = done {
            reader.excuse(error, "link of a note")?;
        }
    }
    let mut inside = BTreeSet::new();
    let mut all = Vec::new();
    for &id in &callouts {
        let record = match reader.record(id) {
            Ok(record) => record,
            Err(error) => {
                reader.excuse(error, "note")?;
                continue;
            }
        };
        let part = own(&record, "DRAUGHTING_CALLOUT");
        let mut contents = Vec::new();
        all_references(part.value(part.count().saturating_sub(1)), &mut contents);
        inside.extend(contents.iter().copied());
        let name = own(&record, "REPRESENTATION_ITEM").text(0).unwrap_or_default();
        all.push((id, name, contents));
    }
    for &id in occurrences.iter().filter(|id| !inside.contains(*id)) {
        let record = match reader.record(id) {
            Ok(record) => record,
            Err(error) => {
                reader.excuse(error, "note")?;
                continue;
            }
        };
        let name = own(&record, "REPRESENTATION_ITEM").text(0).unwrap_or_default();
        all.push((id, name, vec![id]));
    }
    for (id, name, contents) in all {
        if let Err(error) = note(reader, links, numbers, &contexts, &belongs, (id, name, contents), pmi) {
            reader.excuse(error, "note")?;
        }
    }
    Ok(())
}

/// The context of each item of the models that are drawn in.
fn contexts(reader: &mut Reader) -> Result<BTreeMap<u64, u64>, Error> {
    let mut contexts = BTreeMap::new();
    for id in records(reader, &["DRAUGHTING_MODEL"]) {
        let done = (|| -> Result<(), Error> {
            let record = reader.record(id)?;
            let part = own(&record, "REPRESENTATION");
            let (mut items, context) = (Vec::new(), part.reference(2)?);
            all_references(part.value(1), &mut items);
            items.into_iter().for_each(|item| _ = contexts.insert(item, context));
            Ok(())
        })();
        if let Err(error) = done {
            reader.excuse(error, "model of the notes")?;
        }
    }
    Ok(contexts)
}

fn note(
    reader: &mut Reader,
    links: &Links,
    numbers: &[BTreeMap<u64, usize>; 3],
    contexts: &BTreeMap<u64, u64>,
    belongs: &BTreeMap<u64, u64>,
    (id, name, contents): (u64, String, Vec<u64>),
    pmi: &mut Pmi,
) -> Result<(), Error> {
    let found = [id].into_iter().chain(contents.iter().copied()).find_map(|id| contexts.get(&id).copied());
    let Some(context) = found else {
        reader.leave_out("note that stands in no model");
        return Ok(());
    };
    let units = units(reader, context)?;
    let mut lines = Vec::new();
    for occurrence in contents {
        let record = reader.record(occurrence)?;
        // Name, styles, item
        let part = own(&record, "STYLED_ITEM");
        let Some(item) = reference(part.value(part.count().saturating_sub(1))) else {
            reader.leave_out("drawing of a note");
            continue;
        };
        drawn(reader, item, &units, &mut lines)?;
    }
    if lines.is_empty() {
        return Ok(());
    }
    let definition = belongs.get(&id).copied();
    let mut product = 0;
    let mut on = Vec::new();
    if let Some(definition) = definition {
        let [dimensions, tolerances, datums] = numbers;
        // What has been read says to what it belongs; the rest is a shape aspect or the shape of a product
        let known = dimensions
            .get(&definition)
            .map(|&i| pmi.dimensions[i].from.clone())
            .or_else(|| tolerances.get(&definition).map(|&i| pmi.tolerances[i].on.clone()))
            .or_else(|| datums.get(&definition).map(|&i| pmi.datums[i].on.clone()));
        match known {
            Some(spots) => {
                product = spots.first().map_or(0, |spot| spot.product);
                on = spots;
            }
            None => {
                let record = reader.record(definition)?;
                let whole = record.part("PRODUCT_DEFINITION_SHAPE").is_some();
                let (home, spots) = links.spots(reader, definition)?;
                product = home;
                // The shape of the product alone names no spot: it only says where the note is drawn
                on = if whole { Vec::new() } else { spots };
            }
        }
    }
    pmi.notes.push(Note { name, on, lines, product });
    Ok(())
}

/// Adds the lines of one drawn item.
fn drawn(reader: &mut Reader, id: u64, units: &Units, into: &mut Vec<Segment>) -> Result<(), Error> {
    let record = reader.record(id)?;
    if record.part("GEOMETRIC_CURVE_SET").is_some() || record.part("GEOMETRIC_SET").is_some() {
        let part = own(&record, "GEOMETRIC_SET");
        let part = record.part("GEOMETRIC_CURVE_SET").filter(|part| part.count() > 0).unwrap_or(part);
        let mut elements = Vec::new();
        all_references(part.value(part.count().saturating_sub(1)), &mut elements);
        for element in elements {
            let one = reader.record(element)?;
            if CURVES.iter().any(|kind| one.part(kind).is_some()) {
                into.extend(curve::alone(reader, element, units, 0)?);
            } else {
                reader.leave_out("point or surface of a note");
            }
        }
    } else if record.part("TESSELLATED_GEOMETRIC_SET").is_some() {
        let part = own(&record, "TESSELLATED_GEOMETRIC_SET");
        let mut children = Vec::new();
        all_references(part.value(part.count().saturating_sub(1)), &mut children);
        for child in children {
            tessellated(reader, child, units, into)?;
        }
    } else if CURVES.iter().any(|kind| record.part(kind).is_some()) {
        into.extend(curve::alone(reader, id, units, 0)?);
    } else {
        reader.leave_out("letters or filled areas of a note");
    }
    Ok(())
}

/// TESSELLATED_CURVE_SET (name, COORDINATES_LIST, line strips of numbers that count from 1), which may have a place of
/// its own (REPOSITIONED_TESSELLATED_ITEM).
fn tessellated(reader: &mut Reader, id: u64, units: &Units, into: &mut Vec<Segment>) -> Result<(), Error> {
    let record = reader.record(id)?;
    let Some(part) = record.part("TESSELLATED_CURVE_SET") else {
        reader.leave_out("letters or filled areas of a note");
        return Ok(());
    };
    let first = usize::from(record.parts.len() == 1);
    let points = coordinates(reader, &record, part.reference(first)?, units)?;
    let place = match record.part("REPOSITIONED_TESSELLATED_ITEM") {
        Some(part) => Some(reader.frame(part.reference(part.count().saturating_sub(1))?, units)?),
        None => None,
    };
    for strip in part.list(first + 1)? {
        let Value::List(strip) = strip else { return Err(part.error("this strip is no list")) };
        let mut before: Option<Vec3> = None;
        for number in strip {
            let Value::Number(number) = number else { return Err(part.error("this strip is no list of numbers")) };
            let index = (*number >= 1.0 && number.fract() == 0.0).then(|| *number as usize - 1);
            let Some(&p) = index.and_then(|i| points.get(i)) else {
                return Err(part.error("a strip names a point that is not there"));
            };
            let p = place.map_or(p, |frame| frame.point(p));
            if let Some(from) = before
                && let Some(direction) = (p - from).unit()
            {
                let end = (p - from).length();
                into.push(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end });
            }
            before = Some(p);
        }
    }
    Ok(())
}

/// COORDINATES_LIST (name, how many, points).
fn coordinates(reader: &mut Reader, of: &Record, id: u64, units: &Units) -> Result<Vec<Vec3>, Error> {
    let record = reader.record(id)?;
    let Some(part) = record.part("COORDINATES_LIST") else {
        return Err(of.error("this should name a COORDINATES_LIST"));
    };
    let rows = part.rows(part.count().saturating_sub(1), super::super::text::number)?;
    rows.into_iter()
        .map(|row| match row[..] {
            [x, y, z] => {
                let p = Vec3::new(x, y, z) * units.length;
                if p.length() < super::super::FAR { Ok(p) } else { Err(part.error("this point is too far away")) }
            }
            _ => Err(part.error("a point needs three numbers")),
        })
        .collect()
}
