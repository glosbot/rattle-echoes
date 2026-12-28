// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The values with which a design is built.

use crate::python::Value;
use crate::schema::{Parameter, Part, Row, Schema};
use crate::{Result, Stop};
use io::json::Json;

/// A value for every parameter and every switch of a model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings(Vec<(String, Json)>);

impl Settings {
    /// Values as they are. `complete` checks them and adds the missing ones.
    pub fn new(values: Vec<(String, Json)>) -> Settings {
        Settings(values)
    }

    /// The defaults of the schema with these values in their places. A name that the schema does not have is refused.
    pub fn complete(&self, schema: &Schema) -> Result<Settings> {
        let mut all: Vec<(String, Json)> =
            schema.parts.iter().map(|part| (part.switch(), Json::Bool(part.enabled))).collect();
        for parameter in schema.parameters() {
            // Two parts may show the same parameter. A switch may be a parameter too.
            if !all.iter().any(|(key, _)| *key == parameter.key) {
                all.push((parameter.key.clone(), parameter.default.clone()));
            }
        }
        for (key, value) in &self.0 {
            match all.iter_mut().find(|(known, _)| known == key) {
                Some((_, old)) => *old = value.clone(),
                None => return Err(Stop::value(format!("{} has no parameter {key:?}", schema.name))),
            }
        }
        Ok(Settings(all))
    }

    /// All names and values.
    pub fn all(&self) -> &[(String, Json)] {
        &self.0
    }

    /// The value of one parameter in its type.
    #[track_caller]
    pub fn get<T: Setting>(&self, key: &str) -> Result<T> {
        let Some((_, value)) = self.0.iter().find(|(known, _)| known == key) else {
            return Err(Stop::key(key));
        };
        T::read(value).ok_or_else(|| Stop::new("TypeError", format!("{key} has to be {}, not {value:?}", T::KIND)))
    }

    /// The values of one part as Python has them, in the order of the panel and without its switch, for a design that
    /// writes them down or compares them. Python tells whole numbers from others.
    pub fn python(&self, part: &Part) -> Result<Vec<(String, Value)>> {
        let mut values = Vec::new();
        for row in &part.rows {
            let Row::Parameter(Parameter { key, kind, .. }) = row else { continue };
            let value = match kind.as_str() {
                "float" => Value::Float(self.get(key)?),
                "int" => Value::Int(self.get(key)?),
                "bool" | "layer_enable" => Value::Bool(self.get(key)?),
                _ => Value::Text(self.get(key)?),
            };
            values.push((key.clone(), value));
        }
        Ok(values)
    }
}

/// The types that a parameter can have.
pub trait Setting: Sized {
    /// The type in a message.
    const KIND: &'static str;

    /// None when the value has another type.
    fn read(value: &Json) -> Option<Self>;

    /// As it stands in a schema.
    fn json(&self) -> Json;
}

impl Setting for f64 {
    const KIND: &'static str = "a number";

    fn read(value: &Json) -> Option<f64> {
        value.as_number()
    }

    fn json(&self) -> Json {
        Json::Number(*self)
    }
}

impl Setting for i64 {
    const KIND: &'static str = "a whole number";

    fn read(value: &Json) -> Option<i64> {
        // Up to 2 to the 53rd every whole number has its own `f64`.
        value.as_number().filter(|number| number.fract() == 0.0 && number.abs() <= 9e15).map(|number| number as i64)
    }

    fn json(&self) -> Json {
        Json::Number(*self as f64)
    }
}

impl Setting for bool {
    const KIND: &'static str = "true or false";

    fn read(value: &Json) -> Option<bool> {
        if let Json::Bool(value) = value { Some(*value) } else { None }
    }

    fn json(&self) -> Json {
        Json::Bool(*self)
    }
}

impl Setting for String {
    const KIND: &'static str = "a text";

    fn read(value: &Json) -> Option<String> {
        value.as_text().map(str::to_string)
    }

    fn json(&self) -> Json {
        Json::Text(self.clone())
    }
}
