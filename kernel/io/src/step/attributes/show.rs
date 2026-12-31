// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Layers and what is hidden.

use super::super::Reader;
use super::super::extra::{Layer, Spot};
use super::spots::{Index, whole_parts};
use crate::Error;
use std::collections::{BTreeMap, BTreeSet};

/// The layers, in the order of the file.
pub fn layers(reader: &mut Reader, index: &mut Index) -> Result<(), Error> {
    for id in reader.file.all("PRESENTATION_LAYER_ASSIGNMENT") {
        match layer(reader, index, id) {
            Ok(layer) => reader.extra.layers.push(layer),
            Err(error) => reader.excuse(error, "layer")?,
        }
    }
    Ok(())
}

fn layer(reader: &mut Reader, index: &mut Index, id: u64) -> Result<Layer, Error> {
    let record = reader.record(id)?;
    let part = &record.parts[0];
    let mut layer = Layer { name: part.text(0)?, about: part.text(1)?, on: Vec::new() };
    let mut known = BTreeSet::new();
    for item in part.references(2)? {
        let spots = match index.spots(reader, item) {
            Ok(spots) => spots,
            Err(error) => {
                reader.excuse(error, "thing on a layer")?;
                continue;
            }
        };
        if spots.is_empty() {
            let kind = reader.record(item).map_or(String::new(), |r| r.kind());
            reader.leave_out(format!("{kind} on a layer"));
        }
        layer.on.extend(spots.into_iter().filter(|&spot| known.insert(spot)));
    }
    whole_parts(&mut layer.on);
    Ok(layer)
}

/// What the file says not to show (INVISIBILITY).
pub fn hidden(reader: &mut Reader, index: &mut Index) -> Result<(), Error> {
    // The layers by their records, which an INVISIBILITY can name as a whole
    let mut layers = BTreeMap::new();
    let records = reader.file.all("PRESENTATION_LAYER_ASSIGNMENT");
    if records.len() == reader.extra.layers.len() {
        layers = records.into_iter().zip(reader.extra.layers.iter().map(|layer| layer.on.clone())).collect();
    }
    let mut known: BTreeSet<Spot> = BTreeSet::new();
    let mut records = reader.file.all("INVISIBILITY");
    records.extend(reader.file.all("CONTEXT_DEPENDENT_INVISIBILITY"));
    records.sort_unstable();
    for id in records {
        let items = match reader.record(id).and_then(|record| record.parts[0].references(0)) {
            Ok(items) => items,
            Err(error) => {
                reader.excuse(error, "hidden thing")?;
                continue;
            }
        };
        for item in items {
            let spots = match layers.get(&item) {
                Some(spots) => Ok(spots.clone()),
                None => index.spots(reader, item),
            };
            match spots {
                Ok(spots) => {
                    if spots.is_empty() && !layers.contains_key(&item) {
                        reader.leave_out("hidden thing that is no part of the model, such as one use of a part");
                    }
                    reader.extra.hidden.extend(spots.into_iter().filter(|&spot| known.insert(spot)));
                }
                Err(error) => reader.excuse(error, "hidden thing")?,
            }
        }
    }
    whole_parts(&mut reader.extra.hidden);
    Ok(())
}
