// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads sizes and distances: DIMENSIONAL_SIZE and DIMENSIONAL_LOCATION with their kinds, the representation that holds
//! their values, and PLUS_MINUS_TOLERANCE.

use super::super::Reader;
use super::super::text::{Record, reference};
use super::read::{Links, Quantity, all_references, is_location, item_name, measure, own, records, word};
use super::{AngleSide, Dimension, DimensionKind, Limits, Pmi, SizeModifier};
use crate::Error;
use std::collections::BTreeMap;

/// The kinds of record that are a dimension.
const KINDS: [&str; 7] = [
    "DIMENSIONAL_SIZE",
    "ANGULAR_SIZE",
    "DIMENSIONAL_SIZE_WITH_PATH",
    "DIMENSIONAL_LOCATION",
    "DIRECTED_DIMENSIONAL_LOCATION",
    "ANGULAR_LOCATION",
    "DIMENSIONAL_LOCATION_WITH_PATH",
];

/// What the items of a representation say.
#[derive(Default)]
struct Items {
    value: Option<f64>,
    low: Option<f64>,
    high: Option<f64>,
    modifiers: Vec<SizeModifier>,
    digits: Option<(u8, u8)>,
    /// Least, most, exact or in brackets.
    meant: Option<Limits>,
    texts: Vec<String>,
}

/// Reads all dimensions. The answer names the number of each by its record.
pub(super) fn dimensions(reader: &mut Reader, links: &Links, pmi: &mut Pmi) -> Result<BTreeMap<u64, usize>, Error> {
    let mut numbers = BTreeMap::new();
    let ids = records(reader, &KINDS);
    if ids.is_empty() {
        return Ok(numbers);
    }
    // Which representation and which tolerance belong to which dimension
    let mut shown: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for id in records(reader, &["DIMENSIONAL_CHARACTERISTIC_REPRESENTATION"]) {
        if let Err(error) = pair(reader, id, [0, 1], &mut shown) {
            reader.excuse(error, "value of a dimension")?;
        }
    }
    let mut ranges: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for id in records(reader, &["PLUS_MINUS_TOLERANCE"]) {
        if let Err(error) = pair(reader, id, [1, 0], &mut ranges) {
            reader.excuse(error, "tolerance of a dimension")?;
        }
    }
    for id in ids {
        match dimension(reader, links, id, &shown, &ranges) {
            Ok(Some(found)) => {
                numbers.insert(id, pmi.dimensions.len());
                pmi.dimensions.push(found);
            }
            Ok(None) => reader.leave_out("dimension of an unknown kind"),
            Err(error) => reader.excuse(error, "dimension")?,
        }
    }
    Ok(numbers)
}

/// Notes the value `at[1]` of a record under its value `at[0]`.
fn pair(reader: &mut Reader, id: u64, at: [usize; 2], into: &mut BTreeMap<u64, Vec<u64>>) -> Result<(), Error> {
    let record = reader.record(id)?;
    let part = &record.parts[0];
    into.entry(part.reference(at[0])?).or_default().push(part.reference(at[1])?);
    Ok(())
}

/// What the record of a dimension says.
struct What {
    kind: DimensionKind,
    /// The record of the shape aspect from which it is measured, and of the one to which.
    from: u64,
    to: Option<u64>,
    /// Free text that stands in the record.
    about: String,
    side: AngleSide,
}

/// What a dimension measures and between what. `None` where its kind is not known.
fn what(record: &Record) -> Result<Option<What>, Error> {
    let side = |kind: &str| match record.part(kind) {
        // Alone it is behind the values of the kind that it is made from
        Some(part) if record.parts.len() == 1 => word(part.value(part.count().saturating_sub(1))),
        Some(part) => word(part.value(0)),
        None => None,
    };
    let side = match side("ANGULAR_SIZE").or_else(|| side("ANGULAR_LOCATION")).as_deref() {
        Some("small") => AngleSide::Small,
        Some("large") => AngleSide::Large,
        _ => AngleSide::Equal,
    };
    if is_location(record) {
        let angle = record.parts.iter().any(|part| part.kind == "ANGULAR_LOCATION");
        let part = own(record, "SHAPE_ASPECT_RELATIONSHIP");
        let (name, about) = (part.text(0)?, part.text(1)?);
        let (from, to) = (part.reference(2)?, part.reference(3)?);
        let known = DimensionKind::of(&name).filter(|kind| kind.is_distance());
        // Without a known word it is what its record says
        let kind = match known {
            _ if angle => DimensionKind::Angle,
            Some(kind) => kind,
            None => DimensionKind::Distance,
        };
        // A name that is no kind of distance is free text, such as that of an angle
        let free =
            if about.is_empty() && known.is_none() && name != DimensionKind::Angle.word() { name } else { about };
        return Ok(Some(What { kind, from, to: Some(to), about: free, side }));
    }
    let part = own(record, "DIMENSIONAL_SIZE");
    let (on, name) = (part.reference(0)?, part.text(1)?);
    if record.parts.iter().any(|part| part.kind == "ANGULAR_SIZE") {
        let free = if name == DimensionKind::AngularSize.word() { String::new() } else { name };
        return Ok(Some(What { kind: DimensionKind::AngularSize, from: on, to: None, about: free, side }));
    }
    let kind = DimensionKind::of(&name).filter(|kind| !kind.is_distance() && !kind.is_angle());
    Ok(kind.map(|kind| What { kind, from: on, to: None, about: String::new(), side }))
}

fn dimension(
    reader: &mut Reader,
    links: &Links,
    id: u64,
    shown: &BTreeMap<u64, Vec<u64>>,
    ranges: &BTreeMap<u64, Vec<u64>>,
) -> Result<Option<Dimension>, Error> {
    let record = reader.record(id)?;
    let Some(What { kind, from: on, to, about, side: angle }) = what(&record)? else { return Ok(None) };
    if record.parts.iter().any(|part| part.kind.ends_with("_WITH_PATH")) {
        reader.leave_out("path of a dimension");
    }
    let from = links.spots(reader, on)?.1;
    let to = match to {
        Some(to) => links.spots(reader, to)?.1,
        None => Vec::new(),
    };
    let mut items = Items::default();
    let mut name = String::new();
    for &representation in shown.get(&id).into_iter().flatten() {
        let record = reader.record(representation)?;
        let part = own(&record, "REPRESENTATION");
        name = part.text(0)?;
        let mut list = Vec::new();
        all_references(part.value(1), &mut list);
        for item in list {
            items.read(reader, item, kind, 0)?;
        }
    }
    if name.is_empty() {
        name = if about.is_empty() { items.texts.join("; ") } else { about };
    }
    let mut limits = match (items.low, items.high) {
        (Some(low), Some(high)) => Some(Limits::Between { low, high }),
        (None, None) => None,
        _ => {
            reader.leave_out("limit of a dimension without the other one");
            None
        }
    };
    for &range in ranges.get(&id).into_iter().flatten() {
        let found = range_of(reader, range, kind)?;
        if limits.is_some() {
            reader.leave_out("second tolerance of a dimension");
        } else {
            limits = found;
        }
    }
    let limits = match (limits, items.meant) {
        (None, Some(meant)) => meant,
        (Some(limits), meant) => {
            if meant.is_some() {
                reader.leave_out("qualifier of a dimension with limits");
            }
            limits
        }
        (None, None) => Limits::Open,
    };
    let (value, modifiers, digits) = (items.value, items.modifiers, items.digits);
    Ok(Some(Dimension { name, kind, from, to, value, limits, modifiers, digits, angle }))
}

impl Items {
    /// Reads one item of the representation of a dimension.
    fn read(&mut self, reader: &mut Reader, id: u64, kind: DimensionKind, depth: usize) -> Result<(), Error> {
        let record = reader.record(id)?;
        if depth > 8 {
            return Err(record.error("these items hold each other too often"));
        }
        let kinds = |wanted: &str| record.parts.iter().any(|part| part.kind == wanted);
        if kinds("COMPOUND_REPRESENTATION_ITEM") || kinds("SET_REPRESENTATION_ITEM") {
            let part = record.part("COMPOUND_REPRESENTATION_ITEM").unwrap_or(&record.parts[0]);
            let mut list = Vec::new();
            (0..part.count()).for_each(|i| all_references(part.value(i), &mut list));
            for item in list {
                self.read(reader, item, kind, depth + 1)?;
            }
        } else if kinds("DESCRIPTIVE_REPRESENTATION_ITEM") {
            let part = own(&record, "DESCRIPTIVE_REPRESENTATION_ITEM");
            let text = part.text(part.count().saturating_sub(1))?;
            self.text(reader, text);
        } else if kinds("MEASURE_REPRESENTATION_ITEM") || record.parts[0].kind.ends_with("MEASURE_WITH_UNIT") {
            let (value, quantity) = measure(reader, id)?;
            if (quantity == Quantity::Angle) != kind.is_angle() && quantity != Quantity::Plain {
                return Err(record.error("this value is a length where an angle belongs, or the other way round"));
            }
            match item_name(&record).as_str() {
                "upper limit" | "maximum limit" => self.high = Some(value),
                "lower limit" | "minimum limit" => self.low = Some(value),
                "nominal value" | "" => self.value = Some(value),
                _ => reader.leave_out("further value of a dimension"),
            }
            if let Some(part) = record.part("QUALIFIED_REPRESENTATION_ITEM") {
                for qualifier in part.references(part.count().saturating_sub(1))? {
                    self.qualifier(reader, qualifier)?;
                }
            }
        } else {
            // Such as the direction in which a distance is measured
            reader.leave_out("further item of a dimension");
        }
        Ok(())
    }

    fn text(&mut self, reader: &mut Reader, text: String) {
        // Some programs leave out the last two words of the three calculated sizes
        let modifier = SizeModifier::of(&text).or_else(|| SizeModifier::of(&format!("{text} calculated size")));
        match text.as_str() {
            _ if modifier.is_some() => self.modifiers.extend(modifier),
            "theoretical" => self.meant = Some(Limits::Exact),
            "auxiliary" => self.meant = Some(Limits::Reference),
            "" => reader.leave_out("modifier of a dimension without a word"),
            _ => self.texts.push(text),
        }
    }

    fn qualifier(&mut self, reader: &mut Reader, id: u64) -> Result<(), Error> {
        let record = reader.record(id)?;
        if let Some(part) = record.part("TYPE_QUALIFIER") {
            match part.text(0)?.as_str() {
                "minimum" => self.meant = Some(Limits::Least),
                "maximum" => self.meant = Some(Limits::Most),
                _ => reader.leave_out("qualifier of a dimension other than minimum and maximum"),
            }
        } else if let Some(part) = record.part("VALUE_FORMAT_TYPE_QUALIFIER") {
            // Such as 'NR2 2.3': the digits before and behind the point
            let text = part.text(0)?;
            let digits = text
                .rsplit(' ')
                .next()
                .and_then(|last| last.split_once('.'))
                .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
            match digits {
                Some(digits) => self.digits = Some(digits),
                None => reader.leave_out("number format of a dimension"),
            }
        } else {
            reader.leave_out("qualifier of a dimension");
        }
        Ok(())
    }
}

/// TOLERANCE_VALUE (lower bound, upper bound) or LIMITS_AND_FITS (letters, hole or shaft, grade, source).
fn range_of(reader: &mut Reader, id: u64, kind: DimensionKind) -> Result<Option<Limits>, Error> {
    let record = reader.record(id)?;
    if let Some(part) = record.part("TOLERANCE_VALUE") {
        let mut bound = |i: usize| -> Result<f64, Error> {
            let Some(id) = reference(part.value(i)) else { return Err(part.error("a bound is missing here")) };
            let (value, quantity) = measure(reader, id)?;
            if (quantity == Quantity::Angle) != kind.is_angle() && quantity != Quantity::Plain {
                return Err(part.error("this bound is a length where an angle belongs, or the other way round"));
            }
            Ok(value)
        };
        let (below, above) = (bound(0)?, bound(1)?);
        return Ok(Some(Limits::Around { below, above }));
    }
    if let Some(part) = record.part("LIMITS_AND_FITS") {
        let side = part.text(1)?.to_ascii_lowercase();
        let (letters, grade) = (part.text(0)?, part.text(2)?);
        if side != "hole" && side != "shaft" {
            reader.leave_out("fit that is neither of a hole nor of a shaft");
            return Ok(None);
        }
        return Ok(Some(Limits::Fit { letters, grade, hole: side == "hole" }));
    }
    reader.leave_out("tolerance of a dimension of an unknown kind");
    Ok(None)
}
