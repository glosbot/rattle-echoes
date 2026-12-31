// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads dimensions, tolerances and datums: what they belong to. The records of each of the three, and the drawn notes,
//! are read in the files beside this one.

use super::super::Reader;
use super::super::extra::{Spot, Thing};
use super::super::text::{Part, Record, Value, number, reference};
use super::super::unit;
use super::{Pmi, read_dimensions, read_notes, read_tolerances};
use crate::Error;
use std::collections::{BTreeMap, BTreeSet};

/// What a shape aspect of the whole part says about itself, so that nobody misses its faces.
pub(super) const WHOLE: &str = "whole part";

/// What is counted in `Step::left_out` for a place that no face, edge or point of ours stands for.
const NOWHERE: &str = "geometry of a dimension or tolerance";

/// How deep shape aspects may hold each other. Real files need two.
const DEPTH: usize = 12;

/// The links between shape aspects and faces, found once.
#[derive(Default)]
pub(super) struct Links {
    /// The items of a definition (GEOMETRIC_ITEM_SPECIFIC_USAGE and the more general record).
    items: BTreeMap<u64, Vec<u64>>,
    /// The members of a shape aspect that is made of others.
    members: BTreeMap<u64, Vec<u64>>,
    /// The features and targets of a datum.
    pub(super) features: BTreeMap<u64, Vec<u64>>,
    /// The faces on which a datum target lies.
    pub(super) under: BTreeMap<u64, Vec<u64>>,
    /// The records that are datums.
    pub(super) datums: BTreeSet<u64>,
    /// The records that are datum targets.
    pub(super) targets: BTreeSet<u64>,
    /// The representations of each datum target, which hold its place and its sizes.
    pub(super) shapes: BTreeMap<u64, Vec<u64>>,
}

/// Reads them from a file.
pub(in crate::step) fn read(reader: &mut Reader) -> Result<Pmi, Error> {
    let mut pmi = Pmi::default();
    let mut links = Links::default();
    links.read(reader)?;
    let datums = read_tolerances::datums(reader, &links, &mut pmi)?;
    let dimensions = read_dimensions::dimensions(reader, &links, &mut pmi)?;
    let tolerances = read_tolerances::tolerances(reader, &links, &datums, &mut pmi)?;
    read_notes::notes(reader, &links, &[dimensions, tolerances, datums], &mut pmi)?;
    Ok(pmi)
}

/// The values of one kind in a record: of its own part where the record is of several kinds, else all of them.
pub(super) fn own<'r, 'a>(record: &'r Record<'a>, kind: &str) -> &'r Part<'a> {
    record.part(kind).unwrap_or(&record.parts[0])
}

/// The word of an enumeration, in small letters.
pub(super) fn word(value: &Value) -> Option<String> {
    match value {
        Value::Word(word) => Some(word.to_ascii_lowercase()),
        _ => None,
    }
}

/// The references of a value that is one of them, a list of them or a typed list such as SET_REPRESENTATION_ITEM.
pub(super) fn all_references(value: &Value, into: &mut Vec<u64>) {
    match value {
        Value::Ref(id) => into.push(*id),
        Value::List(list) | Value::Typed(_, list) => list.iter().for_each(|value| all_references(value, into)),
        _ => {}
    }
}

/// The records of all of these kinds, each once, in the order of their numbers.
pub(super) fn records(reader: &Reader, kinds: &[&str]) -> Vec<u64> {
    let all: BTreeSet<u64> = kinds.iter().flat_map(|kind| reader.file.with(kind)).collect();
    all.into_iter().collect()
}

/// What a measure is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Quantity {
    /// In millimetres.
    Length,
    /// In radians.
    Angle,
    /// Without a unit that is known here.
    Plain,
}

/// The value of a measure with its unit: a MEASURE_WITH_UNIT of any kind, alone or as one of several kinds.
pub(super) fn measure(reader: &mut Reader, id: u64) -> Result<(f64, Quantity), Error> {
    let record = reader.record(id)?;
    // A record of several kinds has the value in one part; a simple one may have a name in front of it
    let found = record.parts.iter().find_map(|part| {
        (0..part.count().saturating_sub(1)).find_map(|i| {
            let value = number(part.value(i))?;
            Some((value, reference(part.value(i + 1))?))
        })
    });
    let Some((value, unit)) = found else {
        return Err(record.error("this should be a number with a unit"));
    };
    let of = reader.record(unit)?;
    let (factor, quantity) = if of.part("LENGTH_UNIT").is_some() {
        (unit::size(reader, unit, 0)? * 1000.0, Quantity::Length)
    } else if of.part("PLANE_ANGLE_UNIT").is_some() {
        (unit::size(reader, unit, 0)?, Quantity::Angle)
    } else {
        (1.0, Quantity::Plain)
    };
    let value = value * factor;
    if value.is_finite() { Ok((value, quantity)) } else { Err(record.error("this number is too large")) }
}

/// The name of a representation item.
pub(super) fn item_name(record: &Record) -> String {
    own(record, "REPRESENTATION_ITEM").text(0).unwrap_or_default()
}

impl Links {
    fn read(&mut self, reader: &mut Reader) -> Result<(), Error> {
        for id in records(reader, &["GEOMETRIC_ITEM_SPECIFIC_USAGE", "ITEM_IDENTIFIED_REPRESENTATION_USAGE"]) {
            if let Err(error) = self.usage(reader, id) {
                reader.excuse(error, "link of a shape aspect")?;
            }
        }
        self.datums.extend(reader.file.with("DATUM"));
        for kind in ["DATUM_TARGET", "PLACED_DATUM_TARGET_FEATURE"] {
            self.targets.extend(reader.file.with(kind));
        }
        if let Err(error) = self.target_shapes(reader) {
            reader.excuse(error, "shape of a datum target")?;
        }
        let kinds = ["SHAPE_ASPECT_RELATIONSHIP", "SHAPE_ASPECT_DERIVING_RELATIONSHIP", "SHAPE_ASPECT_ASSOCIATIVITY"];
        for kind in kinds {
            for id in reader.file.all(kind) {
                if let Err(error) = self.relationship(reader, id, false) {
                    reader.excuse(error, "relationship of shape aspects")?;
                }
            }
        }
        for id in records(reader, &["FEATURE_FOR_DATUM_TARGET_RELATIONSHIP"]) {
            if let Err(error) = self.relationship(reader, id, true) {
                reader.excuse(error, "relationship of shape aspects")?;
            }
        }
        Ok(())
    }

    /// PROPERTY_DEFINITION (name, description, definition) and SHAPE_DEFINITION_REPRESENTATION (property,
    /// representation).
    fn target_shapes(&mut self, reader: &mut Reader) -> Result<(), Error> {
        if self.targets.is_empty() {
            return Ok(());
        }
        let mut properties = BTreeMap::new();
        for id in records(reader, &["PROPERTY_DEFINITION"]) {
            if let Some(of) = reference(reader.record(id)?.parts[0].value(2))
                && self.targets.contains(&of)
            {
                properties.insert(id, of);
            }
        }
        for id in records(reader, &["SHAPE_DEFINITION_REPRESENTATION"]) {
            let record = reader.record(id)?;
            let part = &record.parts[0];
            if let Some(&of) = properties.get(&part.reference(0)?) {
                self.shapes.entry(of).or_default().push(part.reference(1)?);
            }
        }
        Ok(())
    }

    /// Name, description, definition, representation, identified item.
    fn usage(&mut self, reader: &mut Reader, id: u64) -> Result<(), Error> {
        let record = reader.record(id)?;
        // The drawn notes have their own kind of this record
        if record.part("DRAUGHTING_MODEL_ITEM_ASSOCIATION").is_some() {
            return Ok(());
        }
        let part = own(&record, "ITEM_IDENTIFIED_REPRESENTATION_USAGE");
        let definition = part.reference(2)?;
        let mut items = Vec::new();
        all_references(part.value(4), &mut items);
        self.items.entry(definition).or_default().extend(items);
        Ok(())
    }

    /// Name, description, relating, related.
    fn relationship(&mut self, reader: &mut Reader, id: u64, target: bool) -> Result<(), Error> {
        let record = reader.record(id)?;
        let part = own(&record, "SHAPE_ASPECT_RELATIONSHIP");
        let (a, b) = (part.reference(2)?, part.reference(3)?);
        if target {
            // From the faces to the target; some files have it the other way round
            let (face, target) = if self.targets.contains(&a) { (b, a) } else { (a, b) };
            self.under.entry(target).or_default().push(face);
        } else if self.datums.contains(&b) {
            self.features.entry(b).or_default().push(a);
        } else if self.datums.contains(&a) {
            self.features.entry(a).or_default().push(b);
        } else {
            self.members.entry(a).or_default().push(b);
        }
        Ok(())
    }

    /// What a definition stands for: a product and the spots in it. The definition is a shape aspect, a datum, a
    /// dimension or the shape of a product. Where nothing of ours is found, the whole part is meant, and that is counted.
    pub(super) fn spots(&self, reader: &mut Reader, id: u64) -> Result<(usize, Vec<Spot>), Error> {
        let mut waiting = vec![(id, 0)];
        let mut seen = BTreeSet::new();
        let mut home = None;
        let mut spots: Vec<Spot> = Vec::new();
        let (mut nowhere, mut whole) = (false, false);
        while let Some((id, depth)) = waiting.pop() {
            if !seen.insert(id) {
                continue;
            }
            let record = reader.record(id)?;
            if depth > DEPTH {
                return Err(record.error("shape aspects hold each other too often"));
            }
            // A product itself
            if let Some(part) = record.part("PRODUCT_DEFINITION_SHAPE") {
                home.get_or_insert(product_of(reader, part.reference(2)?)?);
                whole = true;
                continue;
            }
            // A dimension, to which a tolerance can belong, too
            if is_size(&record) {
                waiting.push((own(&record, "DIMENSIONAL_SIZE").reference(0)?, depth + 1));
                continue;
            }
            if is_location(&record) {
                let part = own(&record, "SHAPE_ASPECT_RELATIONSHIP");
                waiting.push((part.reference(3)?, depth + 1));
                waiting.push((part.reference(2)?, depth + 1));
                continue;
            }
            let part = own(&record, "SHAPE_ASPECT");
            let shape = reader.record(part.reference(2)?)?;
            let product = match shape.part("PRODUCT_DEFINITION_SHAPE") {
                Some(shape) => Some(product_of(reader, shape.reference(2)?)?),
                None => None,
            };
            if let Some(product) = product {
                home.get_or_insert(product);
            }
            let whole_here = part.text(1).is_ok_and(|about| about == WHOLE);
            whole |= whole_here;
            if whole_here && let Some(product) = product {
                spots.push(Spot { product, thing: Thing::Product });
            }
            let links = [&self.members, &self.features, &self.under];
            let empty = !self.items.contains_key(&id) && !links.iter().any(|links| links.contains_key(&id));
            nowhere |= empty && !whole_here;
            for &item in self.items.get(&id).into_iter().flatten() {
                let found = reader.spots.get(&item).cloned().unwrap_or_default();
                if found.is_empty() {
                    nowhere = true;
                    continue;
                }
                // One record can have become a face in several products: that of the aspect counts
                let here: Vec<Spot> = found.iter().filter(|spot| Some(spot.product) == product).copied().collect();
                for spot in if here.is_empty() { found } else { here } {
                    if !spots.contains(&spot) {
                        spots.push(spot);
                    }
                }
            }
            let more: Vec<u64> = links.iter().filter_map(|links| links.get(&id)).flatten().copied().collect();
            waiting.extend(more.into_iter().rev().map(|id| (id, depth + 1)));
        }
        let home = home.unwrap_or_else(|| spots.first().map_or(0, |spot| spot.product));
        if spots.is_empty() {
            spots.push(Spot { product: home, thing: Thing::Product });
            nowhere |= !whole;
        }
        if nowhere {
            reader.leave_out(NOWHERE);
        }
        Ok((home, spots))
    }

    /// Whether a shape aspect has faces or members of its own.
    pub(super) fn has_items(&self, id: u64) -> bool {
        self.items.contains_key(&id) || self.members.contains_key(&id) || self.under.contains_key(&id)
    }
}

/// Whether a record is a size of one thing.
fn is_size(record: &Record) -> bool {
    let sizes = ["DIMENSIONAL_SIZE", "ANGULAR_SIZE", "DIMENSIONAL_SIZE_WITH_PATH"];
    record.parts.iter().any(|part| sizes.contains(&part.kind))
}

/// Whether a record is a distance or an angle between two things.
pub(super) fn is_location(record: &Record) -> bool {
    let locations =
        ["DIMENSIONAL_LOCATION", "ANGULAR_LOCATION", "DIRECTED_DIMENSIONAL_LOCATION", "DIMENSIONAL_LOCATION_WITH_PATH"];
    record.parts.iter().any(|part| locations.contains(&part.kind))
}

/// The product of a PRODUCT_DEFINITION, or of the part that a use of one puts in (NEXT_ASSEMBLY_USAGE_OCCURRENCE).
fn product_of(reader: &mut Reader, id: u64) -> Result<usize, Error> {
    let found = |reader: &Reader, id: u64| {
        let spots = reader.spots.get(&id)?;
        spots.iter().find(|spot| spot.thing == Thing::Product).map(|spot| spot.product)
    };
    if let Some(product) = found(reader, id) {
        return Ok(product);
    }
    let record = reader.record(id)?;
    if let Some(part) = record.part("NEXT_ASSEMBLY_USAGE_OCCURRENCE")
        && let Some(product) = found(reader, part.reference(4)?)
    {
        return Ok(product);
    }
    Err(record.error("this is no part of the model"))
}
