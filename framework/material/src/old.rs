// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The former form of the user's list of materials, from the time before there were looks.

use crate::entry::Stored;
use crate::layout::{put, take};
use crate::library::FORMAT;
use crate::material::Material;
use io::json::Json;

/// Whether a file has that form: a list of materials that names no format.
pub(crate) fn is_old(file: &Json) -> bool {
    file.get("format").is_none() && file.get("materials").is_some()
}

/// Gives a file of the former form the present one. What it cannot convert stays as it is and is found by the reader.
pub(crate) fn convert(mut file: Json) -> Json {
    let rows = match take(&mut file, "materials") {
        Some(Json::List(rows)) => Json::List(rows.into_iter().map(convert_row).collect()),
        other => other.unwrap_or(Json::Null),
    };
    put(&mut file, "format", Json::text(FORMAT));
    put(&mut file, "materials", rows);
    file
}

fn convert_row(mut row: Json) -> Json {
    // The oldest files have a plain list of processes. The words are those that the program has used for them.
    match take(&mut row, "processes") {
        Some(Json::List(names)) if names.is_empty() => {}
        Some(Json::List(names)) => {
            let source = Json::text("stored without a source");
            let value = ("value", Json::List(names));
            put(
                &mut row,
                "processes",
                Json::object(vec![value, ("status", Json::text("provisional")), ("source", source)]),
            );
        }
        Some(other) => put(&mut row, "processes", other),
        None => {}
    }
    if row.get("note") == Some(&Json::text("")) {
        take(&mut row, "note");
    }
    let unchanged = row.clone();
    Material::merge(Material::blank(), row).unwrap_or(unchanged)
}
