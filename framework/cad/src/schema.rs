// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the panel of a design offers: its parts, their parameters, and how far each goes. `Schema::json` is what the
//! original's `get_model_schema()` gives.

use io::json::Json;

/// All that can be chosen for one model.
#[derive(Clone, Debug, PartialEq)]
pub struct Schema {
    /// `model_name`: the title of the panel.
    pub name: String,
    /// `components`, in their order in the panel.
    pub parts: Vec<Part>,
    /// Other entries, for example `build_progress`.
    pub more: Vec<(&'static str, Json)>,
}

/// One part of a design with its parameters. `parameters!` writes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its name in the program.
    pub id: String,
    /// Its name in the panel.
    pub name: String,
    /// `enabled_by_default`: whether it is built when nobody says otherwise.
    pub enabled: bool,
    /// `param_key_enable`: the setting that switches it on and off. Without one it is `enable_` and the id.
    pub switch: Option<String>,
    /// Headers and parameters in their order in the panel.
    pub rows: Vec<Row>,
    /// Other entries, for example `description`.
    pub more: Vec<(&'static str, Json)>,
}

/// A line of the panel.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// A title above the parameters that follow.
    Header(String),
    /// Something that can be chosen.
    Parameter(Parameter),
}

/// Something that can be chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    /// Its name in the program and in the settings.
    pub key: String,
    /// `type`: `float`, `int`, `bool`, `string`, `select`, `choice` or `layer_enable`.
    pub kind: String,
    /// Its name in the panel. Some have a `name` among the other entries instead.
    pub label: Option<String>,
    /// Its value when nobody chooses one.
    pub default: Json,
    /// The smallest and the largest value that the panel offers.
    pub range: Option<(f64, f64)>,
    /// From one value to the next in the panel.
    pub step: Option<f64>,
    /// The texts to choose from.
    pub options: Vec<Json>,
    /// Other entries: `tip`, `note`, `tag`, `card`, `unit`, `condition` and so on.
    pub more: Vec<(&'static str, Json)>,
}

impl Schema {
    /// All parameters of all parts.
    pub fn parameters(&self) -> impl Iterator<Item = &Parameter> {
        self.parts.iter().flat_map(|part| &part.rows).filter_map(|row| match row {
            Row::Parameter(parameter) => Some(parameter),
            Row::Header(_) => None,
        })
    }

    /// In the words of the original.
    pub fn json(&self) -> Json {
        let parts = Json::List(self.parts.iter().map(Part::json).collect());
        entries(vec![("model_name", text(&self.name)), ("components", parts)], &self.more)
    }
}

impl Part {
    /// The setting that switches the part on and off.
    pub fn switch(&self) -> String {
        self.switch.clone().unwrap_or_else(|| format!("enable_{}", self.id))
    }

    fn json(&self) -> Json {
        let mut all = vec![("id", text(&self.id)), ("name", text(&self.name))];
        all.push(("enabled_by_default", Json::Bool(self.enabled)));
        if let Some(switch) = &self.switch {
            all.push(("param_key_enable", text(switch)));
        }
        all.push(("params", Json::List(self.rows.iter().map(Row::json).collect())));
        entries(all, &self.more)
    }
}

impl Row {
    fn json(&self) -> Json {
        let parameter = match self {
            Row::Header(label) => return entries(vec![("type", text("header")), ("label", text(label))], &[]),
            Row::Parameter(parameter) => parameter,
        };
        let mut all = vec![("type", text(&parameter.kind)), ("key", text(&parameter.key))];
        if let Some(label) = &parameter.label {
            all.push(("label", text(label)));
        }
        all.push(("default", parameter.default.clone()));
        if let Some((low, high)) = parameter.range {
            all.extend([("min", Json::Number(low)), ("max", Json::Number(high))]);
        }
        if let Some(step) = parameter.step {
            all.push(("step", Json::Number(step)));
        }
        if !parameter.options.is_empty() {
            all.push(("options", Json::List(parameter.options.clone())));
        }
        entries(all, &parameter.more)
    }
}

/// What can stand as another entry of a schema.
pub trait Entry {
    /// As it is written there.
    fn entry(self) -> Json;
}

impl Entry for &str {
    fn entry(self) -> Json {
        text(self)
    }
}

impl Entry for bool {
    fn entry(self) -> Json {
        Json::Bool(self)
    }
}

impl Entry for i32 {
    fn entry(self) -> Json {
        Json::Number(f64::from(self))
    }
}

impl Entry for f64 {
    fn entry(self) -> Json {
        Json::Number(self)
    }
}

impl Entry for Json {
    fn entry(self) -> Json {
        self
    }
}

/// For `condition`: the row is only offered while another parameter has this value.
pub fn when(key: &str, value: &str) -> Json {
    entries(vec![("key", text(key)), ("val", text(value))], &[])
}

fn text(text: &str) -> Json {
    Json::Text(text.to_string())
}

fn entries(first: Vec<(&'static str, Json)>, more: &[(&'static str, Json)]) -> Json {
    let all = first.into_iter().chain(more.iter().cloned());
    Json::Object(all.map(|(key, value)| (key.to_string(), value)).collect())
}
