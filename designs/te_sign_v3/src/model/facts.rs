// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What is told about a layer besides its bodies: how wide, how many, which mode.

use cad::python::Value;

/// The facts about a layer under the names of the original. The note on a finished sign has them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts(Vec<(String, Value)>);

impl From<Vec<(&'static str, Value)>> for Facts {
    fn from(facts: Vec<(&'static str, Value)>) -> Facts {
        Facts(facts.into_iter().map(|(name, value)| (name.to_string(), value)).collect())
    }
}

impl Facts {
    /// For the note of a build.
    pub fn value(&self) -> Value {
        Value::Map(self.0.clone())
    }

    /// A fact as it is.
    fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().find(|(known, _)| known == name).map(|(_, value)| value)
    }

    /// A number of things.
    pub fn whole(&self, name: &str) -> Option<i64> {
        match self.get(name) {
            Some(Value::Int(count)) => Some(*count),
            _ => None,
        }
    }

    /// Yes or no.
    pub fn flag(&self, name: &str) -> Option<bool> {
        match self.get(name) {
            Some(Value::Bool(flag)) => Some(*flag),
            _ => None,
        }
    }

    /// A list of names.
    pub fn names(&self, name: &str) -> Vec<&str> {
        let Some(Value::List(items)) = self.get(name) else { return Vec::new() };
        let names = items.iter().filter_map(|item| match item {
            Value::Text(name) => Some(name.as_str()),
            _ => None,
        });
        names.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fact_is_what_it_was_told_as() {
        let facts = Facts::from(vec![
            ("strip_count", Value::Int(73)),
            ("strip_width_mm", Value::Float(38.5)),
            ("clipped", Value::Bool(true)),
            ("rib_ids", Value::List(vec![Value::Text("S02".to_string())])),
        ]);
        assert_eq!(facts.whole("strip_count"), Some(73));
        assert_eq!(facts.whole("strip_width_mm"), None);
        assert_eq!(facts.flag("clipped"), Some(true));
        assert_eq!(facts.names("rib_ids"), ["S02"]);
        assert_eq!(facts.whole("lid"), None);
    }
}
