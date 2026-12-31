// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads datums with their targets, datum systems, geometric tolerances of all kinds and their zones.

use super::super::Reader;
use super::super::text::{Record, Value, reference};
use super::super::unit::units;
use super::read::{Links, Quantity, all_references, item_name, measure, own, records, word};
use super::{Datum, DatumModifier, DatumReference, Pmi, Target, TargetShape, Tolerance, ToleranceKind};
use super::{ToleranceModifier, Unit, ValuedModifier, Zone};
use crate::Error;
use geom::Frame;
use std::collections::BTreeMap;

/// Reads all datums. The answer names the number of each by its record.
pub(super) fn datums(reader: &mut Reader, links: &Links, pmi: &mut Pmi) -> Result<BTreeMap<u64, usize>, Error> {
    let mut numbers = BTreeMap::new();
    for &id in &links.datums {
        match datum(reader, links, id) {
            Ok(found) => {
                numbers.insert(id, pmi.datums.len());
                pmi.datums.push(found);
            }
            Err(error) => reader.excuse(error, "datum")?,
        }
    }
    Ok(numbers)
}

/// DATUM (name, description, shape, product definitional, letter).
fn datum(reader: &mut Reader, links: &Links, id: u64) -> Result<Datum, Error> {
    let record = reader.record(id)?;
    let part = own(&record, "DATUM");
    let letter = part.text(part.count().saturating_sub(1))?;
    let mut datum = Datum { letter, ..Datum::default() };
    let mut targets = 0;
    for &feature in links.features.get(&id).into_iter().flatten() {
        if links.targets.contains(&feature) {
            targets += 1;
            match target(reader, links, feature) {
                Ok(Some(target)) => datum.targets.push(target),
                Ok(None) => reader.leave_out("datum target of an unknown kind"),
                Err(error) => reader.excuse(error, "datum target")?,
            }
            continue;
        }
        for spot in links.spots(reader, feature)?.1 {
            if !datum.on.contains(&spot) {
                datum.on.push(spot);
            }
        }
    }
    // The datum may have faces of its own, too
    if datum.on.is_empty() && (links.has_items(id) || targets == 0) {
        datum.on = links.spots(reader, id)?.1;
    }
    Ok(datum)
}

/// A datum target: (name, kind of shape, shape, product definitional, number), its sizes and its place in a
/// representation of its own, and its faces.
fn target(reader: &mut Reader, links: &Links, id: u64) -> Result<Option<Target>, Error> {
    let record = reader.record(id)?;
    let kind = own(&record, "SHAPE_ASPECT").text(1)?.to_ascii_lowercase();
    let numbered = own(&record, "DATUM_TARGET");
    let number = numbered.text(numbered.count().saturating_sub(1))?;
    let Ok(number) = number.trim().parse() else {
        return Err(record.error("the number of this datum target is no number"));
    };
    let on = if links.has_items(id) { links.spots(reader, id)?.1 } else { Vec::new() };
    let mut frame = Frame::WORLD;
    let mut sizes: BTreeMap<String, f64> = BTreeMap::new();
    for &representation in links.shapes.get(&id).into_iter().flatten() {
        let record = reader.record(representation)?;
        let part = own(&record, "REPRESENTATION");
        let mut items = Vec::new();
        all_references(part.value(1), &mut items);
        let units = units(reader, part.reference(2)?)?;
        for item in items {
            let record = reader.record(item)?;
            if record.part("AXIS2_PLACEMENT_3D").is_some() {
                frame = reader.frame(item, &units)?;
            } else {
                sizes.insert(item_name(&record), measure(reader, item)?.0);
            }
        }
    }
    let size = |name: &str| {
        let value = sizes.get(name).copied();
        value.ok_or_else(|| record.error(format!("this datum target has no {name}")))
    };
    let shape = match kind.as_str() {
        "point" => TargetShape::Point,
        "line" => TargetShape::Line(size("target length")?),
        "rectangle" => TargetShape::Rectangle(size("target length")?, size("target width")?),
        "circle" => TargetShape::Circle(size("target diameter")?),
        "area" | "" => TargetShape::Area,
        _ => return Ok(None),
    };
    Ok(Some(Target { number, shape, frame, on }))
}

/// The zone of a tolerance.
#[derive(Default)]
struct Zoned {
    zone: Zone,
    projected: Option<f64>,
}

/// The zone of each tolerance, from TOLERANCE_ZONE (name, description, shape, product definitional, tolerances, form)
/// and PROJECTED_ZONE_DEFINITION (zone, boundaries, end, length).
fn zones(reader: &mut Reader) -> Result<BTreeMap<u64, Zoned>, Error> {
    let mut zones: BTreeMap<u64, Zoned> = BTreeMap::new();
    let mut of_zone: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for id in records(reader, &["TOLERANCE_ZONE"]) {
        let done = (|| -> Result<(), Error> {
            let record = reader.record(id)?;
            let part = own(&record, "TOLERANCE_ZONE");
            // As one of several kinds it holds only its own two values
            let at = part.count().saturating_sub(2);
            let tolerances = part.references(at)?;
            let form = reader.record(part.reference(at + 1)?)?;
            let form = form.parts[0].text(0)?.to_ascii_lowercase();
            let zone = match form.as_str() {
                "cylindrical or circular" | "within a circle" | "within a cylinder" => Zone::Diameter,
                "spherical" | "within a sphere" => Zone::Sphere,
                _ => Zone::Width,
            };
            for &tolerance in &tolerances {
                zones.entry(tolerance).or_default().zone = zone;
            }
            of_zone.insert(id, tolerances);
            Ok(())
        })();
        if let Err(error) = done {
            reader.excuse(error, "tolerance zone")?;
        }
    }
    for id in records(reader, &["PROJECTED_ZONE_DEFINITION"]) {
        let done = (|| -> Result<(), Error> {
            let record = reader.record(id)?;
            let part = &record.parts[0];
            let zone = part.reference(0)?;
            let length = measure(reader, part.reference(3)?)?.0;
            for &tolerance in of_zone.get(&zone).into_iter().flatten() {
                zones.entry(tolerance).or_default().projected = Some(length);
            }
            Ok(())
        })();
        if let Err(error) = done {
            reader.excuse(error, "projected tolerance zone")?;
        }
    }
    // Zones of other kinds say more than a tolerance of ours holds
    for _ in records(reader, &["NON_UNIFORM_ZONE_DEFINITION"]) {
        reader.leave_out("zone of a width that is not the same everywhere");
    }
    for id in records(reader, &["RUNOUT_ZONE_ORIENTATION"]) {
        let record = match reader.record(id) {
            Ok(record) => record,
            Err(error) => {
                reader.excuse(error, "direction of a run-out zone")?;
                continue;
            }
        };
        let part = &record.parts[0];
        // Some programs write one with no angle for every zone
        let angle = reference(part.value(part.count().saturating_sub(1)));
        let value = angle.map_or(Ok(0.0), |id| measure(reader, id).map(|m| m.0));
        if value.unwrap_or(1.0) != 0.0 {
            reader.leave_out("direction of a run-out zone");
        }
    }
    Ok(zones)
}

/// Reads all geometric tolerances. The answer names the number of each by its record.
pub(super) fn tolerances(
    reader: &mut Reader,
    links: &Links,
    datums: &BTreeMap<u64, usize>,
    pmi: &mut Pmi,
) -> Result<BTreeMap<u64, usize>, Error> {
    let mut kinds: Vec<&str> = ToleranceKind::ALL.iter().map(|kind| kind.word()).collect();
    kinds.extend(["GEOMETRIC_TOLERANCE", "MODIFIED_GEOMETRIC_TOLERANCE"]);
    let ids = records(reader, &kinds);
    let mut numbers = BTreeMap::new();
    if ids.is_empty() {
        return Ok(numbers);
    }
    for _ in records(reader, &["GEOMETRIC_TOLERANCE_RELATIONSHIP"]) {
        reader.leave_out("relationship between tolerances");
    }
    let zones = zones(reader)?;
    for id in ids {
        match tolerance(reader, links, datums, &zones, id) {
            Ok(Some(found)) => {
                numbers.insert(id, pmi.tolerances.len());
                pmi.tolerances.push(found);
            }
            Ok(None) => reader.leave_out("geometric tolerance of an unknown kind"),
            Err(error) => reader.excuse(error, "tolerance")?,
        }
    }
    Ok(numbers)
}

/// The value of a part of a record that names one more thing.
fn extra<'a>(record: &Record<'a>, kind: &str, index: usize) -> Option<Value<'a>> {
    record.part(kind).map(|part| part.value(index).clone())
}

/// GEOMETRIC_TOLERANCE (name, description, value, shape aspect) and what the other kinds of the record add.
fn tolerance(
    reader: &mut Reader,
    links: &Links,
    datums: &BTreeMap<u64, usize>,
    zones: &BTreeMap<u64, Zoned>,
    id: u64,
) -> Result<Option<Tolerance>, Error> {
    let record = reader.record(id)?;
    let kind = record.parts.iter().find_map(|part| ToleranceKind::of(part.kind));
    let Some(kind) = kind else { return Ok(None) };
    let base = own(&record, "GEOMETRIC_TOLERANCE");
    let name = base.text(0)?;
    let value = length(reader, base.reference(2)?)?;
    let target = base.reference(3)?;
    let on = links.spots(reader, target)?.1;
    let all_around = reader.record(target)?.part("ALL_AROUND_SHAPE_ASPECT").is_some();
    let simple = record.parts.len() == 1;
    let references = match record.part("GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE") {
        Some(part) => part.references(part.count().saturating_sub(1))?,
        None if simple && base.count() > 4 => base.references(4)?,
        None => Vec::new(),
    };
    let mut modifiers = Vec::new();
    if let Some(Value::List(list)) = extra(&record, "GEOMETRIC_TOLERANCE_WITH_MODIFIERS", 0) {
        for value in &list {
            match word(value).and_then(|word| ToleranceModifier::of(&word)) {
                Some(modifier) => modifiers.push(modifier),
                None => reader.leave_out("modifier of a tolerance"),
            }
        }
    }
    // The older way of AP214
    if let Some(value) = extra(&record, "MODIFIED_GEOMETRIC_TOLERANCE", 0) {
        match word(&value).as_deref() {
            Some("maximum_material_condition") => modifiers.push(ToleranceModifier::MaximumMaterial),
            Some("least_material_condition") => modifiers.push(ToleranceModifier::LeastMaterial),
            _ => {}
        }
    }
    let most = match extra(&record, "GEOMETRIC_TOLERANCE_WITH_MAXIMUM_TOLERANCE", 0) {
        Some(value) => Some(length(reader, needed(&record, &value)?)?),
        None => None,
    };
    let unequal = match extra(&record, "UNEQUALLY_DISPOSED_GEOMETRIC_TOLERANCE", 0) {
        Some(value) => Some(length(reader, needed(&record, &value)?)?),
        None => None,
    };
    let per = per(reader, &record)?;
    let mut found = Vec::new();
    for reference in references {
        datum_reference(reader, reference, datums, &mut found, 0)?;
    }
    // Old files give each reference its place, and several in one place are one common datum
    found.sort_by_key(|(place, _)| *place);
    let mut compartments: Vec<(usize, DatumReference)> = Vec::new();
    for (place, one) in found {
        match compartments.last_mut() {
            Some((last, all)) if *last == place => {
                all.datums.extend(one.datums);
                all.modifiers.extend(one.modifiers);
            }
            _ => compartments.push((place, one)),
        }
    }
    let datums = compartments.into_iter().map(|(_, one)| one).collect();
    let zoned = zones.get(&id);
    Ok(Some(Tolerance {
        name,
        kind,
        value,
        zone: zoned.map_or(Zone::Width, |z| z.zone),
        on,
        modifiers,
        datums,
        projected: zoned.and_then(|z| z.projected),
        most,
        unequal,
        per,
        all_around,
    }))
}

fn needed(record: &Record, value: &Value) -> Result<u64, Error> {
    reference(value).ok_or_else(|| record.error("a value of this tolerance is missing"))
}

fn length(reader: &mut Reader, id: u64) -> Result<f64, Error> {
    match measure(reader, id)? {
        (value, Quantity::Length | Quantity::Plain) => Ok(value),
        _ => Err(reader.record(id)?.error("this should be a length")),
    }
}

/// GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT (size) and _WITH_DEFINED_AREA_UNIT (shape of the piece, second size).
fn per(reader: &mut Reader, record: &Record) -> Result<Option<Unit>, Error> {
    let Some(first) = extra(record, "GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT", 0) else { return Ok(None) };
    let first = length(reader, needed(record, &first)?)?;
    let Some(shape) = extra(record, "GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT", 0) else {
        return Ok(Some(Unit::Length(first)));
    };
    let second = extra(record, "GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT", 1).and_then(|v| reference(&v));
    Ok(match (word(&shape).as_deref(), second) {
        (Some("square"), _) => Some(Unit::Square(first)),
        (Some("rectangular"), Some(second)) => Some(Unit::Rectangle(first, length(reader, second)?)),
        (Some("circular"), _) => Some(Unit::Circle(first)),
        _ => {
            reader.leave_out("shape of the piece of a tolerance");
            None
        }
    })
}

/// One compartment of a frame, with its place in the frame: from a DATUM_SYSTEM (name, description, shape, product
/// definitional, compartments), a DATUM_REFERENCE_COMPARTMENT or an old DATUM_REFERENCE (place, datum).
fn datum_reference(
    reader: &mut Reader,
    id: u64,
    datums: &BTreeMap<u64, usize>,
    into: &mut Vec<(usize, DatumReference)>,
    depth: usize,
) -> Result<(), Error> {
    let record = reader.record(id)?;
    let part = &record.parts[0];
    if record.part("DATUM_SYSTEM").is_some() {
        if depth > 0 {
            return Err(record.error("a datum system inside another one"));
        }
        let part = own(&record, "DATUM_SYSTEM");
        for id in part.references(part.count().saturating_sub(1))? {
            datum_reference(reader, id, datums, into, depth + 1)?;
        }
    } else if part.kind == "DATUM_REFERENCE" {
        let place = part.whole(0)?;
        let number = number_of(&record, datums, part.reference(1)?)?;
        into.push((place, DatumReference { datums: vec![number], ..DatumReference::default() }));
    } else if part.kind == "DATUM_REFERENCE_COMPARTMENT" {
        let mut one = DatumReference::default();
        base(reader, &record, part.value(4), datums, &mut one, 0)?;
        modifiers(reader, part.value(5), &mut one)?;
        into.push((into.len(), one));
    } else {
        return Err(record.error(format!("{} is not a datum reference", record.kind())));
    }
    Ok(())
}

fn number_of(record: &Record, datums: &BTreeMap<u64, usize>, id: u64) -> Result<usize, Error> {
    datums.get(&id).copied().ok_or_else(|| record.error(format!("#{id} is not a datum")))
}

/// What a compartment names: a datum, or several in COMMON_DATUM_LIST as DATUM_REFERENCE_ELEMENT records.
fn base(
    reader: &mut Reader,
    record: &Record,
    value: &Value,
    datums: &BTreeMap<u64, usize>,
    into: &mut DatumReference,
    depth: usize,
) -> Result<(), Error> {
    let mut list = Vec::new();
    all_references(value, &mut list);
    for id in list {
        if let Some(&number) = datums.get(&id) {
            into.datums.push(number);
            continue;
        }
        let element = reader.record(id)?;
        let part = &element.parts[0];
        if part.kind != "DATUM_REFERENCE_ELEMENT" || depth > 0 {
            return Err(record.error(format!("#{id} is not a datum")));
        }
        base(reader, &element, part.value(4), datums, into, depth + 1)?;
        modifiers(reader, part.value(5), into)?;
    }
    if into.datums.is_empty() {
        return Err(record.error("this compartment names no datum"));
    }
    Ok(())
}

/// `$`, or a list of SIMPLE_DATUM_REFERENCE_MODIFIER(.X.) and references to DATUM_REFERENCE_MODIFIER_WITH_VALUE.
fn modifiers(reader: &mut Reader, value: &Value, into: &mut DatumReference) -> Result<(), Error> {
    let Value::List(list) = value else { return Ok(()) };
    for one in list {
        match one {
            Value::Ref(id) => {
                let record = reader.record(*id)?;
                let part = &record.parts[0];
                let kind = word(part.value(0)).and_then(|word| ValuedModifier::of(&word));
                match (kind, reference(part.value(1))) {
                    (Some(kind), Some(value)) => into.valued.push((kind, length(reader, value)?)),
                    (Some(_), None) => reader.leave_out("datum modifier without its value"),
                    _ => reader.leave_out("modifier of a datum"),
                }
            }
            Value::Word(_) | Value::Typed(..) => {
                let found = match one {
                    Value::Typed(_, values) => values.first().and_then(word),
                    one => word(one),
                };
                match found.and_then(|word| DatumModifier::of(&word)) {
                    Some(modifier) => into.modifiers.push(modifier),
                    None => reader.leave_out("modifier of a datum"),
                }
            }
            _ => reader.leave_out("modifier of a datum"),
        }
    }
    Ok(())
}
