// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Materials and properties (PROPERTY_DEFINITION with a representation).

use super::super::Reader;
use super::super::extra::{Material, Property, Spot, Value};
use super::super::text::{Record, reference};
use super::measure::{density, measure, value};
use super::spots::{Index, items};
use crate::Error;
use std::collections::BTreeMap;

/// What one thing is made of, as far as it has been found.
#[derive(Default)]
struct Made {
    name: Option<String>,
    about: String,
    density: Option<f64>,
}

/// Materials in the order in which their parts are first named.
#[derive(Default)]
struct Materials {
    of: BTreeMap<Spot, Vec<Made>>,
    order: Vec<Spot>,
}

impl Materials {
    fn at(&mut self, spot: Spot) -> &mut Vec<Made> {
        if !self.of.contains_key(&spot) {
            self.order.push(spot);
        }
        self.of.entry(spot).or_default()
    }

    fn name(&mut self, spot: Spot, name: String, about: String) {
        let all = self.at(spot);
        match all.iter_mut().find(|made| made.name.as_ref().is_none_or(|n| *n == name)) {
            Some(made) => {
                made.name = Some(name);
                if made.about.is_empty() {
                    made.about = about;
                }
            }
            None => all.push(Made { name: Some(name), about, density: None }),
        }
    }

    fn density(&mut self, spot: Spot, density: f64) {
        let all = self.at(spot);
        match all.iter_mut().find(|made| made.density.is_none_or(|d| d == density)) {
            Some(made) => made.density = Some(density),
            None => all.push(Made { density: Some(density), ..Made::default() }),
        }
    }

    /// Those with the same name, text and density become one.
    fn finish(mut self) -> Vec<Material> {
        let mut result: Vec<Material> = Vec::new();
        for spot in self.order {
            for made in self.of.remove(&spot).unwrap_or_default() {
                let (name, about) = (made.name.unwrap_or_default(), made.about);
                let same = |m: &&mut Material| m.name == name && m.about == about && m.density == made.density;
                match result.iter_mut().find(same) {
                    Some(material) => material.on.push(spot),
                    None => result.push(Material { name, about, density: made.density, on: vec![spot] }),
                }
            }
        }
        result
    }
}

/// Words that name a property are compared without their case and with blanks for underscores.
fn plain(text: &str) -> String {
    text.trim().to_lowercase().replace('_', " ")
}

pub fn read(reader: &mut Reader, index: &mut Index) -> Result<(), Error> {
    let mut materials = Materials::default();
    let mut records = reader.file.all("PROPERTY_DEFINITION_REPRESENTATION");
    records.extend(reader.file.all("MATERIAL_PROPERTY_REPRESENTATION"));
    records.sort_unstable();
    for id in records {
        if let Err(error) = property(reader, index, id, &mut materials) {
            reader.excuse(error, "property")?;
        }
    }
    for id in reader.file.all("MATERIAL_DESIGNATION") {
        if let Err(error) = designation(reader, index, id, &mut materials) {
            reader.excuse(error, "material")?;
        }
    }
    reader.extra.materials = materials.finish();
    Ok(())
}

/// A MATERIAL_DESIGNATION: a name for things.
fn designation(reader: &mut Reader, index: &mut Index, id: u64, materials: &mut Materials) -> Result<(), Error> {
    let record = reader.record(id)?;
    let part = &record.parts[0];
    let name = part.text(0)?;
    for on in part.references(1)? {
        let spots = index.spots(reader, on)?;
        if spots.is_empty() {
            reader.leave_out("material of something that is no part of the model");
        }
        spots.into_iter().for_each(|spot| materials.name(spot, name.clone(), String::new()));
    }
    Ok(())
}

/// One representation of a property.
fn property(reader: &mut Reader, index: &mut Index, id: u64, materials: &mut Materials) -> Result<(), Error> {
    let record = reader.record(id)?;
    let part = &record.parts[0];
    let (definition, representation) = (part.reference(0)?, part.reference(1)?);
    let definition = reader.record(definition)?;
    let material_kind = definition.part("MATERIAL_PROPERTY").is_some();
    // The representation of a shape is none of a property
    let Some(of) = definition.part("PROPERTY_DEFINITION").or(definition.part("MATERIAL_PROPERTY")) else {
        return Ok(());
    };
    let name = of.text(0)?;
    let target = of.reference(2)?;
    // Those of dimensions and tolerances are read with them, those of documents with the documents
    if plain(&name).starts_with("pmi ") || plain(&name) == "document property" {
        return Ok(());
    }
    let representation = reader.record(representation)?;
    let own = representation.part("REPRESENTATION").unwrap_or(&representation.parts[0]);
    let about = plain(&own.text(0).unwrap_or_default());
    let is_material = material_kind || plain(&name) == "material property";
    let spots = index.spots(reader, target)?;
    if spots.is_empty() {
        let kind = reader.record(target).map_or(String::new(), |r| r.kind());
        reader.leave_out(format!("property of a {kind}"));
        return Ok(());
    }
    for id in items(&representation) {
        let item = match reader.record(id) {
            Ok(item) => item,
            Err(error) => {
                reader.excuse(error, "value of a property")?;
                continue;
            }
        };
        if item.part("AXIS2_PLACEMENT_3D").is_some() {
            continue;
        }
        let label = label(&item);
        if is_material && material(reader, &item, &label, &about, &spots, materials)? {
            continue;
        }
        let found = match of_item(reader, &item, representation_context(&representation)) {
            Ok(Some(found)) => found,
            Ok(None) => {
                reader.leave_out(format!("value of a property of the kind {}", item.kind()));
                continue;
            }
            Err(error) => {
                reader.excuse(error, "value of a property")?;
                continue;
            }
        };
        let other = |text: &&String| !text.is_empty() && *text != "user defined attribute";
        let label =
            if label.is_empty() { [&about, &name].into_iter().find(other).cloned().unwrap_or_default() } else { label };
        let properties = spots.iter().map(|&on| Property { name: label.clone(), value: found.clone(), on });
        reader.extra.properties.extend(properties);
    }
    Ok(())
}

/// The name of an item of a representation.
fn label(item: &Record) -> String {
    let part = item.part("REPRESENTATION_ITEM").unwrap_or(&item.parts[0]);
    part.text(0).unwrap_or_default()
}

fn representation_context(record: &Record) -> Option<u64> {
    let part = record.part("REPRESENTATION").unwrap_or(&record.parts[0]);
    reference(part.value(2))
}

/// An item of a property of a material. False for one that is a property like any other.
fn material(
    reader: &mut Reader,
    item: &Record,
    label: &str,
    about: &str,
    spots: &[Spot],
    materials: &mut Materials,
) -> Result<bool, Error> {
    if let Some(part) = item.part("DESCRIPTIVE_REPRESENTATION_ITEM") {
        let text = part.text(part.count().saturating_sub(1))?;
        let says_name = matches!(plain(label).as_str(), "material name" | "material" | "name");
        if !(says_name || about == "material name") {
            return Ok(false);
        }
        let (name, about) = if says_name { (text, String::new()) } else { (label.to_string(), text) };
        spots.iter().for_each(|&spot| materials.name(spot, name.clone(), about.clone()));
        return Ok(true);
    }
    if item.part("MEASURE_REPRESENTATION_ITEM").is_none() {
        return Ok(false);
    }
    let (number, unit) = measure(reader, item)?;
    let says_density = plain(label).starts_with("density") || about == "density";
    match density(number, unit) {
        Some(found) if says_density || unit.is_some_and(|u| u.powers == Some([-3, 1])) => {
            spots.iter().for_each(|&spot| materials.density(spot, found));
            Ok(true)
        }
        _ if says_density => {
            reader.leave_out("density with a unit that is not one of density");
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// The value of an item; `None` for a kind that is not known.
fn of_item(reader: &mut Reader, item: &Record, context: Option<u64>) -> Result<Option<Value>, Error> {
    if let Some(part) = item.part("DESCRIPTIVE_REPRESENTATION_ITEM") {
        return Ok(Some(Value::Text(part.text(part.count().saturating_sub(1))?)));
    }
    if item.part("MEASURE_REPRESENTATION_ITEM").is_some() {
        let (number, unit) = measure(reader, item)?;
        return value(number, unit).map(Some).map_err(|text| item.error(text));
    }
    for kind in ["VALUE_REPRESENTATION_ITEM", "INTEGER_REPRESENTATION_ITEM", "REAL_REPRESENTATION_ITEM"] {
        if let Some(part) = item.part(kind) {
            return Ok(Some(Value::Number(part.number(part.count().saturating_sub(1))?)));
        }
    }
    if let Some(part) = item.part("BOOLEAN_REPRESENTATION_ITEM") {
        let yes = part.flag(part.count().saturating_sub(1))?;
        return Ok(Some(Value::Text(if yes { "true" } else { "false" }.into())));
    }
    if let Some(part) = item.part("CARTESIAN_POINT") {
        let numbers = part.numbers(part.count().saturating_sub(1))?;
        let [x, y, z] = numbers[..] else {
            return Err(part.error("a place needs three numbers"));
        };
        let context = context.ok_or_else(|| item.error("the units of this place are not said"))?;
        let units = super::super::unit::units(reader, context)?;
        let place = num::Vec3::new(x, y, z) * units.length;
        return Ok(Some(Value::Place(place)));
    }
    Ok(None)
}
