// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Reading an object of a file field by field, so that every fault is found and named at once.

use crate::entry::Sourced;
use crate::layout::take;
use crate::stated::Stated;
use io::json::Json;

/// The fields of one JSON object, taken out one by one. What is missing, of the wrong kind or left over is a fault.
/// A fault names the field and never its value, because the stock is private.
pub(crate) struct Fields<'a> {
    what: String,
    value: Json,
    faults: &'a mut Vec<String>,
}

impl<'a> Fields<'a> {
    pub fn open(what: String, value: Json, faults: &'a mut Vec<String>) -> Fields<'a> {
        if !matches!(value, Json::Object(_)) {
            faults.push(format!("{what} is not an object"));
        }
        Fields { what, value, faults }
    }

    pub fn fault(&mut self, fault: &str) {
        self.faults.push(format!("{}: {fault}", self.what));
    }

    /// Calls this object `what` from now on.
    pub fn call(&mut self, what: String) {
        self.what = what;
    }

    /// The value of a field that may be missing.
    pub fn take(&mut self, key: &str) -> Option<Json> {
        take(&mut self.value, key)
    }

    /// The value of a field that has to be there.
    pub fn need(&mut self, key: &str) -> Option<Json> {
        let value = self.take(key);
        if value.is_none() && matches!(self.value, Json::Object(_)) {
            self.fault(&format!("{key:?} is missing"));
        }
        value
    }

    pub fn text(&mut self, key: &str) -> String {
        match self.need(key) {
            Some(Json::Text(text)) => return text,
            Some(_) => self.fault(&format!("{key:?} is not a text")),
            None => {}
        }
        String::new()
    }

    /// A text, or `null`, or nothing.
    pub fn maybe_text(&mut self, key: &str) -> Option<String> {
        match self.take(key) {
            Some(Json::Text(text)) => return Some(text),
            None | Some(Json::Null) => {}
            Some(_) => self.fault(&format!("{key:?} is not a text")),
        }
        None
    }

    /// One of a few words, which has to be there. `name` gives the word of a value. Nothing after a fault.
    pub fn word<T: Copy>(&mut self, key: &str, all: &[T], name: fn(T) -> &'static str) -> Option<T> {
        let Json::Text(text) = self.need(key)? else {
            self.fault(&format!("{key:?} is not a text"));
            return None;
        };
        let found = all.iter().copied().find(|one| name(*one) == text);
        if found.is_none() {
            let words: Vec<&str> = all.iter().map(|one| name(*one)).collect();
            self.fault(&format!("{key:?} is {text:?} and not one of {}", words.join(", ")));
        }
        found
    }

    pub fn number(&mut self, key: &str) -> f64 {
        match self.need(key) {
            Some(Json::Number(number)) => return number,
            Some(_) => self.fault(&format!("{key:?} is not a number")),
            None => {}
        }
        0.0
    }

    /// A number, or nothing.
    pub fn number_if_there(&mut self, key: &str) -> Option<f64> {
        match self.take(key) {
            None => return None,
            Some(Json::Number(number)) => return Some(number),
            Some(_) => self.fault(&format!("{key:?} is not a number")),
        }
        None
    }

    /// A number, or `null`. The field has to be there.
    pub fn maybe_number(&mut self, key: &str) -> Option<f64> {
        match self.need(key) {
            Some(Json::Number(number)) => return Some(number),
            None | Some(Json::Null) => {}
            Some(_) => self.fault(&format!("{key:?} is not a number")),
        }
        None
    }

    /// A whole number, or nothing.
    pub fn maybe_whole(&mut self, key: &str) -> Option<i64> {
        match self.take(key) {
            None => return None,
            Some(Json::Number(number)) if number == number.floor() && number.abs() < 1e15 => {
                return Some(number as i64);
            }
            Some(_) => self.fault(&format!("{key:?} is not a whole number")),
        }
        None
    }

    /// `true`, `false`, or nothing.
    pub fn maybe_bool(&mut self, key: &str) -> Option<bool> {
        match self.take(key) {
            None => return None,
            Some(Json::Bool(value)) => return Some(value),
            Some(_) => self.fault(&format!("{key:?} is neither true nor false")),
        }
        None
    }

    /// A list of texts. A missing list is an empty one.
    pub fn texts(&mut self, key: &str) -> Vec<String> {
        let values = self.list(key).unwrap_or_default();
        match texts(values) {
            Some(texts) => texts,
            None => {
                self.fault(&format!("{key:?} has something that is not a text"));
                Vec::new()
            }
        }
    }

    /// A list, or nothing.
    pub fn list(&mut self, key: &str) -> Option<Vec<Json>> {
        match self.take(key) {
            Some(Json::List(values)) => return Some(values),
            None => {}
            Some(_) => self.fault(&format!("{key:?} is not a list")),
        }
        None
    }

    /// A value with its origin. A missing one is unknown.
    pub fn sourced<T>(&mut self, key: &str, of: impl Fn(Json) -> Result<T, String>) -> Sourced<T> {
        match self.inner(key) {
            Some(mut inner) => {
                let sourced = Sourced::read(&mut inner, of);
                inner.close();
                sourced
            }
            None => Sourced::unknown(),
        }
    }

    /// The object in a field, or nothing if the field is `null` or missing.
    pub fn inner(&mut self, key: &str) -> Option<Fields<'_>> {
        match self.take(key) {
            None | Some(Json::Null) => None,
            Some(value) => Some(Fields::open(format!("{}, {key:?}", self.what), value, &mut *self.faults)),
        }
    }

    /// The object in a field that may be missing or `null`, which are two different things here. `read` gives nothing
    /// after a fault.
    pub fn stated<T>(&mut self, key: &str, read: fn(Fields<'_>) -> Option<T>) -> Stated<T> {
        if self.value.get(key).is_none() {
            return Stated::Open;
        }
        self.inner(key).and_then(read).map_or(Stated::Nothing, Stated::This)
    }

    /// The object in a field that has to be there, or nothing if the field is `null`.
    pub fn need_inner(&mut self, key: &str) -> Option<Fields<'_>> {
        match self.need(key) {
            None | Some(Json::Null) => None,
            Some(value) => Some(Fields::open(format!("{}, {key:?}", self.what), value, &mut *self.faults)),
        }
    }

    /// Every field has to be used up by now.
    pub fn close(mut self) {
        let Json::Object(fields) = std::mem::replace(&mut self.value, Json::Null) else { return };
        for (key, _) in fields {
            self.fault(&format!("there is no field {key:?}"));
        }
    }

    /// Closes an entry of the library, and says more about a field that only stock has.
    pub fn close_entry(mut self) {
        for key in ["brand", "line", "place", "amount", "price", "revision"] {
            if self.take(key).is_some() {
                self.fault(&format!("{key:?} belongs to stock, which is private and never in a library"));
            }
        }
        self.close();
    }
}

/// The texts of a list, unless something in it is not a text or is blank.
pub(crate) fn texts(values: Vec<Json>) -> Option<Vec<String>> {
    let mut texts = Vec::new();
    for value in values {
        match value {
            Json::Text(text) if !text.trim().is_empty() => texts.push(text),
            _ => return None,
        }
    }
    Some(texts)
}
