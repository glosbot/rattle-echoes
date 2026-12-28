// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The JSON files beside the designs. A key that is not there is a `KeyError`, as in Python.

use crate::{Outside, Result, Stop};
use io::json::Json;

/// `json.loads(path.read_text())`
pub fn read(outside: &dyn Outside, path: &str) -> Result<Json> {
    Json::read(outside.text(path)?.as_bytes()).map_err(|error| Stop::new("JSONDecodeError", error.to_string()))
}

/// What a design takes out of an object.
pub trait Entries {
    /// `object[key]`
    fn entry(&self, key: &str) -> Result<&Json>;
    /// The same for a number.
    fn number(&self, key: &str) -> Result<f64>;
    /// The same for a list.
    fn list(&self, key: &str) -> Result<&[Json]>;
}

impl Entries for Json {
    #[track_caller]
    fn entry(&self, key: &str) -> Result<&Json> {
        self.get(key).ok_or_else(|| Stop::key(key))
    }

    #[track_caller]
    fn number(&self, key: &str) -> Result<f64> {
        self.entry(key)?.as_number().ok_or_else(|| Stop::new("TypeError", format!("'{key}' is not a number")))
    }

    #[track_caller]
    fn list(&self, key: &str) -> Result<&[Json]> {
        self.entry(key)?.as_list().ok_or_else(|| Stop::new("TypeError", format!("'{key}' is not a list")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_key_that_is_missing_or_wrong() {
        let object = Json::object([("width", Json::Number(2.4)), ("places", Json::List(Vec::new()))]);
        assert_eq!(object.number("width"), Ok(2.4));
        assert_eq!(object.list("places"), Ok(&[][..]));
        assert_eq!(object.number("height").unwrap_err().last_line(), "KeyError: 'height'");
        assert_eq!(object.number("places").unwrap_err().last_line(), "TypeError: 'places' is not a number");
    }
}
