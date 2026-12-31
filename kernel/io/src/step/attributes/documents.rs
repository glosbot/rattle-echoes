// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Other files that a file names.

use super::super::Reader;
use super::super::extra::{Document, Spot};
use super::super::text::{Record, Value as Field, reference};
use super::spots::{Index, items};
use crate::Error;
use std::collections::{BTreeMap, BTreeSet};

/// The documents by their records, in the order of the file.
#[derive(Default)]
struct Found {
    all: BTreeMap<u64, Document>,
}

impl Found {
    fn on(&mut self, id: u64, spots: &[Spot]) {
        let Some(document) = self.all.get_mut(&id) else { return };
        for spot in spots {
            if !document.on.contains(spot) {
                document.on.push(*spot);
            }
        }
    }
}

pub fn read(reader: &mut Reader, index: &mut Index) -> Result<(), Error> {
    let mut found = Found::default();
    for id in reader.file.with("DOCUMENT_FILE") {
        match file(reader, id) {
            Ok(document) => _ = found.all.insert(id, document),
            Err(error) => reader.excuse(error, "document")?,
        }
    }
    formats(reader, &mut found)?;
    // A DOCUMENT can stand for a product of its own, whose definition has the files
    let mut files: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let mut formations: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for id in reader.file.all("PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS") {
        let done = reader.record(id).and_then(|record| {
            let part = &record.parts[0];
            Ok((part.reference(2)?, part.references(4)?))
        });
        match done {
            Ok((formation, documents)) => {
                if let Some(spots) = reader.spots.get(&id).cloned() {
                    documents.iter().for_each(|&document| found.on(document, &spots));
                }
                formations.entry(formation).or_default().extend(documents);
            }
            Err(error) => reader.excuse(error, "document")?,
        }
    }
    for id in reader.file.all("DOCUMENT_PRODUCT_EQUIVALENCE") {
        let done = reader.record(id).and_then(|record| {
            let part = &record.parts[0];
            Ok((part.reference(2)?, part.reference(3)?))
        });
        match done {
            Ok((document, product)) => {
                let all = formations.get(&product).into_iter().flatten().copied();
                files.entry(document).or_default().extend(all);
            }
            Err(error) => reader.excuse(error, "document")?,
        }
    }
    for id in reader.file.with("APPLIED_DOCUMENT_REFERENCE") {
        if let Err(error) = applied(reader, index, id, &files, &mut found) {
            reader.excuse(error, "document")?;
        }
    }
    for id in reader.file.all("APPLIED_EXTERNAL_IDENTIFICATION_ASSIGNMENT") {
        if let Err(error) = external(reader, index, id, &mut found) {
            reader.excuse(error, "document")?;
        }
    }
    reader.extra.documents = found.all.into_values().collect();
    Ok(())
}

/// DOCUMENT_FILE(identifier, name, ...) or DOCUMENT(identifier, name, description, kind).
fn file(reader: &mut Reader, id: u64) -> Result<Document, Error> {
    let record = reader.record(id)?;
    let part = record.part("DOCUMENT").unwrap_or(&record.parts[0]);
    let (mut name, about) = (part.text(0)?, part.text(2)?);
    if name.is_empty() {
        name = part.text(1)?;
    }
    Ok(Document { name, about, on: Vec::new() })
}

/// The format of a file stands in a property of it.
fn formats(reader: &mut Reader, found: &mut Found) -> Result<(), Error> {
    for id in reader.file.all("PROPERTY_DEFINITION_REPRESENTATION") {
        // What is wrong with the other properties has been said where they were read
        let Some((target, representation)) = of_document(reader, id, found) else { continue };
        match format(reader, representation) {
            Ok(Some(format)) => {
                if let Some(document) = found.all.get_mut(&target) {
                    document.about = format;
                }
            }
            Ok(None) => {}
            Err(error) => reader.excuse(error, "format of a document")?,
        }
    }
    Ok(())
}

/// The document and the representation of a property that is one of a document.
fn of_document(reader: &mut Reader, id: u64, found: &Found) -> Option<(u64, u64)> {
    let record = reader.record(id).ok()?;
    let (definition, representation) = (record.parts[0].reference(0).ok()?, record.parts[0].reference(1).ok()?);
    let definition = reader.record(definition).ok()?;
    let target = reference(definition.part("PROPERTY_DEFINITION")?.value(2))?;
    found.all.contains_key(&target).then_some((target, representation))
}

fn format(reader: &mut Reader, representation: u64) -> Result<Option<String>, Error> {
    for item in items(&reader.record(representation)?) {
        let item: Record = reader.record(item)?;
        if let Some(part) = item.part("DESCRIPTIVE_REPRESENTATION_ITEM")
            && part.text(0)?.eq_ignore_ascii_case("data format")
        {
            return Ok(Some(part.text(1)?));
        }
    }
    Ok(None)
}

/// APPLIED_DOCUMENT_REFERENCE(document, source, items).
fn applied(
    reader: &mut Reader,
    index: &mut Index,
    id: u64,
    files: &BTreeMap<u64, Vec<u64>>,
    found: &mut Found,
) -> Result<(), Error> {
    let record = reader.record(id)?;
    let part = record.part("DOCUMENT_REFERENCE").filter(|p| p.count() > 0).unwrap_or(&record.parts[0]);
    let document = part.reference(0)?;
    let list = record.part("APPLIED_DOCUMENT_REFERENCE").unwrap_or(&record.parts[0]);
    let mut spots = Vec::new();
    for item in list.references(list.count().saturating_sub(1))? {
        let more = index.spots(reader, item)?;
        if more.is_empty() {
            reader.leave_out("document of something that is no part of the model");
        }
        spots.extend(more);
    }
    let all: BTreeSet<u64> = files.get(&document).into_iter().flatten().copied().collect();
    if all.is_empty() {
        // A document without a file: it has its own name
        if let std::collections::btree_map::Entry::Vacant(place) = found.all.entry(document) {
            place.insert(file(reader, document)?);
        }
        found.on(document, &spots);
    }
    all.into_iter().for_each(|one| found.on(one, &spots));
    Ok(())
}

/// APPLIED_EXTERNAL_IDENTIFICATION_ASSIGNMENT(identifier, role, source, items): says where a file lies, or gives a part
/// a name in another place.
fn external(reader: &mut Reader, index: &mut Index, id: u64, found: &mut Found) -> Result<(), Error> {
    let record = reader.record(id)?;
    let part = &record.parts[0];
    let name = part.text(0)?;
    let items = part.references(part.count().saturating_sub(1))?;
    let mut spots = Vec::new();
    for item in &items {
        if let Some(document) = found.all.get_mut(item) {
            if document.about.is_empty() && document.name != name {
                document.about = name.clone();
            }
        } else {
            spots.extend(index.spots(reader, *item)?);
        }
    }
    if !spots.is_empty() {
        let mut document = Document { name, about: String::new(), on: Vec::new() };
        if let Some(source) = reference(part.value(2)) {
            let source = reader.record(source)?;
            // The identifier of the source is often written with its type
            let about = match source.parts[0].value(0) {
                Field::Typed(_, values) => values.first(),
                other => Some(other),
            };
            if let Some(Field::Text(about)) = about
                && *about != document.name
            {
                document.about = about.clone();
            }
        }
        document.on = spots;
        found.all.insert(id, document);
    }
    Ok(())
}
