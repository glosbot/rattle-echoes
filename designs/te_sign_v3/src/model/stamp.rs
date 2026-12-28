// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The mark on a finished sign: attributes on its component that say with which settings it was built and what its layers
//! are.

use super::layers::Layer;
use cad::python::Value;
use cad::*;

/// The group of the attributes.
const GROUP: &str = "te_sign_v3";
/// Their names.
const STAMP: &str = "build_params_hash";
const NOTE: &str = "built_meta";

/// Settings that say nothing about the bodies: how they are looked at, and what else is done with them. So do all whose
/// names begin with `pose_dz_`.
const NOT_BUILT: [&str; 6] =
    ["pose_only", "pose_preset", "pose_gap_in", "isolate_layer", "build_book", "force_rebuild"];

/// The settings that shape the bodies, as JSON in the order of their names.
pub fn of_bodies(panel: Schema, settings: &Settings) -> Result<String> {
    let mut values: Vec<(String, Value)> = Vec::new();
    for part in panel.parts {
        values.push((part.switch(), Value::Bool(settings.get(&part.switch())?)));
        values.extend(settings.python(&part)?);
    }
    values.retain(|(key, _)| !NOT_BUILT.contains(&key.as_str()) && !key.starts_with("pose_dz_"));
    values.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(Value::Map(values).json(true))
}

/// Puts the stamp on a sign, and a note about its layers, and tells it in the log. The sign is good without them, so an
/// error only goes into the log.
///
/// The original also writes the bodies and the sketch of each layer into the note, as the text that Python has for an
/// object, with its place in the memory: another one in every run. Nobody reads that, and it is left out here.
#[track_caller]
pub fn write(app: &Application, artifact: &Component, stamp: &str, layers: &[Layer]) -> Result<()> {
    let put = |name: &str, text: &str| artifact.attributes()?.add(GROUP, name, text);
    or_log(app, "Model: book-cache hash write skipped", put(STAMP, stamp))?;
    let note = layers.iter().map(note_of).collect::<Result<_>>()?;
    or_log(app, "Model: book-cache built-meta write skipped", put(NOTE, &Value::List(note).json(false)))?;
    app.log(&format!("BOOK_CACHE: stamped build hash {}… on TE_Sign.", &stamp[..12]))
}

fn note_of(layer: &Layer) -> Result<Value> {
    let entry = |name: &str, value: Value| (name.to_string(), value);
    Ok(Value::Map(vec![
        entry("lid", Value::Text(layer.id.clone())),
        entry("occ_name", Value::Text(layer.occurrence.component()?.name()?)),
        entry("z0_mm", Value::Float(layer.span.back)),
        entry("z1_mm", Value::Float(layer.span.front)),
        entry("res", layer.facts.value()),
    ]))
}

/// Goes on after an error, with a line in the log.
#[track_caller]
pub fn or_log<T>(app: &Application, what: &str, step: Result<T>) -> Result<Option<T>> {
    match step {
        Ok(value) => Ok(Some(value)),
        Err(stop) if stop.missing => Err(stop),
        Err(stop) => {
            app.log(&format!("{what}: {}", stop.text))?;
            Ok(None)
        }
    }
}
