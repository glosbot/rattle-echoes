// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What stands in the settings of a step: as it was written, and as it is worked out.

use crate::{EdgeRef, FaceRef};
use num::{Error, Result};

/// What was written into a setting. What a text means is up to the kind of the setting: a formula for a length, a word for a
/// choice, a name for a body.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// A formula, a word, one name, or some text.
    Written(String),
    /// Names of bodies or sketches.
    Names(Vec<String>),
    /// Faces that were chosen.
    Faces(Vec<FaceRef>),
    /// Edges that were chosen.
    Edges(Vec<EdgeRef>),
    /// The lines of a table, such as the corners of an outline or the places of holes.
    Rows(Vec<Row>),
}

/// A line of a table. Its key stays when lines are put in or taken out, so that what is made of it keeps its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Its own in the table.
    pub key: u32,
    /// A formula for each column. Columns at the end can be missing, where they have a default.
    pub cells: Vec<String>,
}

/// What a setting is when its formulas are worked out: lengths in millimetres, angles in radians.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A length, an angle or a plain number.
    Number(f64),
    /// A whole number.
    Count(u32),
    /// On or off.
    Switch(bool),
    /// A word or a text.
    Text(String),
    /// Names of bodies or sketches.
    Names(Vec<String>),
    /// Numbers of faces, each with the name of its body.
    Faces(Vec<(String, u32)>),
    /// Numbers of edges, each with the name of its body.
    Edges(Vec<(String, u32)>),
    /// The keys of the lines with their numbers.
    Rows(Vec<(u32, Vec<f64>)>),
}

impl Entry {
    /// A table with the keys 1, 2, 3 and so on.
    pub fn table<T: ToString>(rows: impl IntoIterator<Item = Vec<T>>) -> Entry {
        let cells = |cells: Vec<T>| cells.iter().map(ToString::to_string).collect();
        Entry::Rows((1..).zip(rows).map(|(key, row)| Row { key, cells: cells(row) }).collect())
    }

    /// Puts a line behind the one with a key, or before all others, and gives its new key. The others keep theirs.
    pub fn insert_row<T: ToString>(&mut self, behind: Option<u32>, cells: Vec<T>) -> Result<u32> {
        let Entry::Rows(rows) = self else { return Err(Error::argument("this setting is no table")) };
        let place = match behind {
            None => 0,
            Some(key) => 1 + place_of(rows, key)?,
        };
        let key = rows.iter().map(|row| row.key).max().unwrap_or(0) + 1;
        rows.insert(place, Row { key, cells: cells.iter().map(ToString::to_string).collect() });
        Ok(key)
    }

    /// Takes a line out of a table.
    pub fn remove_row(&mut self, key: u32) -> Result<()> {
        let Entry::Rows(rows) = self else { return Err(Error::argument("this setting is no table")) };
        let place = place_of(rows, key)?;
        rows.remove(place);
        Ok(())
    }

    /// Writes other formulas into a line of a table.
    pub fn change_row<T: ToString>(&mut self, key: u32, cells: Vec<T>) -> Result<()> {
        let Entry::Rows(rows) = self else { return Err(Error::argument("this setting is no table")) };
        let place = place_of(rows, key)?;
        rows[place].cells = cells.iter().map(ToString::to_string).collect();
        Ok(())
    }
}

fn place_of(rows: &[Row], key: u32) -> Result<usize> {
    let place = rows.iter().position(|row| row.key == key);
    place.ok_or_else(|| Error::argument(format!("the table has no line {key}")))
}

impl From<&str> for Entry {
    fn from(text: &str) -> Entry {
        Entry::Written(text.into())
    }
}

impl From<String> for Entry {
    fn from(text: String) -> Entry {
        Entry::Written(text)
    }
}

impl From<f64> for Entry {
    fn from(number: f64) -> Entry {
        Entry::Written(number.to_string())
    }
}

impl From<u32> for Entry {
    fn from(number: u32) -> Entry {
        Entry::Written(number.to_string())
    }
}

impl From<bool> for Entry {
    fn from(is: bool) -> Entry {
        Entry::Written(if is { "yes" } else { "no" }.into())
    }
}

impl From<Vec<String>> for Entry {
    fn from(names: Vec<String>) -> Entry {
        Entry::Names(names)
    }
}

impl From<&[&str]> for Entry {
    fn from(names: &[&str]) -> Entry {
        Entry::Names(names.iter().map(ToString::to_string).collect())
    }
}

impl<const N: usize> From<[&str; N]> for Entry {
    fn from(names: [&str; N]) -> Entry {
        Entry::from(&names[..])
    }
}

impl From<Vec<FaceRef>> for Entry {
    fn from(faces: Vec<FaceRef>) -> Entry {
        Entry::Faces(faces)
    }
}

impl From<Vec<EdgeRef>> for Entry {
    fn from(edges: Vec<EdgeRef>) -> Entry {
        Entry::Edges(edges)
    }
}
