// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The difference between "it has none" and "nobody has said".

use io::json::Json;

/// A part of a look that may be missing, on purpose or because nobody has thought of it yet.
#[derive(Clone, Debug, PartialEq)]
pub enum Stated<T> {
    /// Nobody has said whether the look has one. The field is absent, and the look is unfinished.
    Open,
    /// The look has none, on purpose. The field is `null`.
    Nothing,
    /// The look has this one.
    This(T),
}

impl<T> Stated<T> {
    /// What it has, if it has one.
    pub fn get(&self) -> Option<&T> {
        match self {
            Stated::This(value) => Some(value),
            Stated::Open | Stated::Nothing => None,
        }
    }

    /// Whether somebody still has to decide.
    pub fn is_open(&self) -> bool {
        matches!(self, Stated::Open)
    }

    /// Adds the field to those of an object, unless it is open.
    pub(crate) fn write(&self, key: &'static str, to: &mut Vec<(&'static str, Json)>, write: fn(&T) -> Json) {
        match self {
            Stated::Open => {}
            Stated::Nothing => to.push((key, Json::Null)),
            Stated::This(value) => to.push((key, write(value))),
        }
    }
}
