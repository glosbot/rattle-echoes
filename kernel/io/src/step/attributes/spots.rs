// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which parts of the model a record names, also where it does so through other records.

use super::super::Reader;
use super::super::extra::{Spot, Thing};
use super::super::text::{Record, Value, reference};
use crate::Error;
use std::collections::{BTreeMap, BTreeSet};

/// How many records are followed for one name. Real files need five.
const STEPS: usize = 100_000;

/// What has to be known about a file before names can be followed.
pub struct Index {
    /// The products by their own representation.
    main: BTreeMap<u64, Vec<Spot>>,
    /// What belongs to a SHAPE_ASPECT: the records that are said to be it.
    aspects: BTreeMap<u64, Vec<u64>>,
    /// The products by their PRODUCT and their PRODUCT_DEFINITION_FORMATION.
    pub of_product: BTreeMap<u64, Vec<Spot>>,
}

impl Index {
    /// Goes once over the records that link others to shapes.
    pub fn new(reader: &mut Reader) -> Result<Index, Error> {
        let mut index = Index { main: BTreeMap::new(), aspects: BTreeMap::new(), of_product: BTreeMap::new() };
        for id in reader.file.all("SHAPE_DEFINITION_REPRESENTATION") {
            if let Err(error) = index.shown(reader, id) {
                reader.excuse(error, "shape of a part or of a detail")?;
            }
        }
        for kind in ["GEOMETRIC_ITEM_SPECIFIC_USAGE", "ITEM_IDENTIFIED_REPRESENTATION_USAGE"] {
            for id in reader.file.all(kind) {
                if let Err(error) = index.used(reader, id) {
                    reader.excuse(error, "detail of a shape")?;
                }
            }
        }
        let products: Vec<(u64, Spot)> = reader
            .spots
            .iter()
            .flat_map(|(&id, spots)| spots.iter().filter(|s| s.thing == Thing::Product).map(move |&s| (id, s)))
            .collect();
        for (id, spot) in products {
            // A part whose records cannot be followed here has been reported with its name
            let Ok(definition) = reader.record(id) else { continue };
            let Ok(formation) = definition.parts[0].reference(2) else { continue };
            index.of_product.entry(formation).or_default().push(spot);
            let Ok(formation) = reader.record(formation) else { continue };
            if let Ok(product) = formation.parts[0].reference(2) {
                index.of_product.entry(product).or_default().push(spot);
            }
        }
        Ok(index)
    }

    /// One SHAPE_DEFINITION_REPRESENTATION: of a product, or of a detail of one.
    fn shown(&mut self, reader: &mut Reader, id: u64) -> Result<(), Error> {
        let record = reader.record(id)?;
        let (definition, representation) = (record.parts[0].reference(0)?, record.parts[0].reference(1)?);
        let definition = reader.record(definition)?;
        let Some(part) = definition.part("PRODUCT_DEFINITION_SHAPE").or(definition.part("PROPERTY_DEFINITION")) else {
            return Ok(());
        };
        let of = part.reference(2)?;
        if let Some(spots) = reader.spots.get(&of) {
            self.main.entry(representation).or_default().extend(spots.iter().copied());
        } else if reader.record(of).is_ok_and(|of| is_aspect(&of)) && reader.record(representation).is_ok() {
            let items = items(&reader.record(representation)?);
            self.aspects.entry(of).or_default().extend(items);
        }
        Ok(())
    }

    /// One record that says which item of a representation a SHAPE_ASPECT is.
    fn used(&mut self, reader: &mut Reader, id: u64) -> Result<(), Error> {
        let record = reader.record(id)?;
        let part = &record.parts[0];
        let mut items = Vec::new();
        match part.value(4) {
            Value::Ref(item) => items.push(*item),
            Value::List(list) => items.extend(list.iter().filter_map(reference)),
            Value::Typed(_, values) => {
                for value in values {
                    if let Value::List(list) = value {
                        items.extend(list.iter().filter_map(reference));
                    }
                }
            }
            _ => return Err(part.error("this should name an item of a representation")),
        }
        self.aspects.entry(part.reference(2)?).or_default().extend(items);
        Ok(())
    }

    /// The parts that a record names: itself, the things in it, or what it is a description of. Each once, in the order
    /// of the file. Empty for what names nothing of the model.
    pub fn spots(&mut self, reader: &mut Reader, id: u64) -> Result<Vec<Spot>, Error> {
        let mut found = Vec::new();
        let mut seen = BTreeSet::new();
        let mut known = BTreeSet::new();
        let mut waiting = vec![id];
        let mut steps = 0;
        while let Some(id) = waiting.pop() {
            steps += 1;
            if steps > STEPS || !seen.insert(id) {
                continue;
            }
            let direct = reader.spots.get(&id).or_else(|| self.main.get(&id));
            if let Some(spots) = direct {
                found.extend(spots.iter().copied().filter(|&spot| known.insert(spot)));
                continue;
            }
            let record = reader.record(id)?;
            let mut next = Vec::new();
            if is_aspect(&record) {
                match self.aspects.get(&id) {
                    Some(items) => next.extend(items.iter().copied()),
                    None => next.push(record.parts[0].reference(2)?),
                }
            } else if let Some(part) = record.part("PRODUCT_DEFINITION_SHAPE") {
                next.push(part.reference(2)?);
            } else if let Some(spots) = self.of_product.get(&id) {
                found.extend(spots.iter().copied().filter(|&spot| known.insert(spot)));
            } else if record.part("STYLED_ITEM").or(record.part("OVER_RIDING_STYLED_ITEM")).is_some() {
                next.push(record.parts.iter().find(|p| p.count() > 2).map_or(Ok(0), |p| p.reference(2))?);
            } else if let Some(at) = holds(&record) {
                next.extend(at);
            }
            next.reverse();
            waiting.extend(next);
        }
        Ok(found)
    }
}

fn is_aspect(record: &Record) -> bool {
    const KINDS: [&str; 6] = [
        "SHAPE_ASPECT",
        "COMPOSITE_SHAPE_ASPECT",
        "CENTRE_OF_SYMMETRY",
        "ALL_AROUND_SHAPE_ASPECT",
        "DIMENSIONAL_SIZE_FEATURE",
        "COMPOSITE_GROUP_SHAPE_ASPECT",
    ];
    record.parts.iter().any(|part| KINDS.contains(&part.kind))
}

/// The records that a representation, a set of curves or a shell holds. `None` for other records.
fn holds(record: &Record) -> Option<Vec<u64>> {
    let part = record.part("REPRESENTATION").unwrap_or(&record.parts[0]);
    let kind = part.kind;
    let set = kind.ends_with("_SET") || kind.ends_with("_SHELL") || kind.ends_with("_MODEL");
    if !(set || kind.ends_with("REPRESENTATION")) {
        return None;
    }
    Some(items(record))
}

/// The items of a representation or a set.
pub fn items(record: &Record) -> Vec<u64> {
    let part = record.part("REPRESENTATION").unwrap_or(&record.parts[0]);
    part.list(1).map(|list| list.iter().filter_map(reference).collect()).unwrap_or_default()
}

/// A part that is meant as a whole stands for its bodies and single things: these are taken away.
pub fn whole_parts(spots: &mut Vec<Spot>) {
    let whole: BTreeSet<usize> = spots.iter().filter(|s| s.thing == Thing::Product).map(|s| s.product).collect();
    spots.retain(|s| !(whole.contains(&s.product) && matches!(s.thing, Thing::Body(_) | Thing::Single(_))));
}
