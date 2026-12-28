// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A material that a design has made for itself: the copy of an entry of the library, with the values of the design.

use crate::entry::{Entry, Form, Stored};
use crate::error::{Error, Why};
use crate::layout::{lay_out, put, take};
use crate::material::Material;
use crate::shelf::MODEL;
use io::json::Json;

/// A material that only one design has, complete: its scene needs no entry of the library beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneMaterial {
    material: Material,
    based_on: String,
}

impl SceneMaterial {
    /// `copy` is the copy as the design has left it, `name` the name that the design has given it, `based_on` the id of
    /// the entry that was copied. The id gets the end that no entry of the library has, so the two never meet.
    pub fn new(mut copy: Material, name: &str, based_on: &str) -> SceneMaterial {
        copy.head.id.push_str(MODEL);
        copy.head.name = name.to_string();
        SceneMaterial { material: copy, based_on: based_on.to_string() }
    }

    /// The material, with the values of the design.
    pub fn material(&self) -> &Material {
        &self.material
    }

    /// The id of the entry of the library that was copied.
    pub fn based_on(&self) -> &str {
        &self.based_on
    }

    /// The material as JSON, in the form of an answer about the library, and `basedOn`. It is checked before.
    pub fn write(&self) -> Result<String, Error> {
        Error::unless_empty(Why::Wrong, self.faults())?;
        let mut row = self.material.write(Form::Answer { built_in: false, favourite: false, shared: false });
        put(&mut row, "basedOn", Json::text(&self.based_on));
        Ok(lay_out(&row))
    }

    /// Reads what `write` has given. The error names every fault.
    pub fn read(row: &str) -> Result<SceneMaterial, Error> {
        let mut row = Json::read(row.as_bytes()).map_err(|fault| Error::new(Why::Json, fault.to_string()))?;
        let mut faults = Vec::new();
        let based_on = match take(&mut row, "basedOn") {
            Some(Json::Text(id)) => id,
            _ => {
                faults.push("the material has no \"basedOn\" that is a text".to_string());
                String::new()
            }
        };
        // These follow from the rest, or are the same for every material of a design.
        for key in ["builtIn", "favourite", "kind", "densityGcm3"] {
            take(&mut row, key);
        }
        let made = SceneMaterial { material: Material::read(row, &mut faults), based_on };
        // The rules say little about a material that could not be read.
        if faults.is_empty() {
            faults = made.faults();
        }
        Error::unless_empty(Why::Wrong, faults)?;
        Ok(made)
    }

    fn faults(&self) -> Vec<String> {
        let id = &self.material.head.id;
        let mut faults = self.material.wrong_values();
        if !id.ends_with(MODEL) || self.based_on.ends_with(MODEL) {
            faults.push(format!(
                "only the id of a material that a design has made ends in {MODEL:?}, not that of its entry"
            ));
        }
        faults.into_iter().map(|fault| format!("material {id:?}: {fault}")).collect()
    }
}
