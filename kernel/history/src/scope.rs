// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Works out formulas and settings of a design: which name means what, in which unit, within which limits.

use crate::formula::{Name, evaluate};
use crate::{Column, Design, Entry, Kind, Library, Operation, Quantity, Setting, Step, Value, Varied};
use num::{Error, Result};
use std::collections::BTreeMap;

/// The settings of a step worked out, and those with faces and edges as they are written.
pub(crate) type Worked = (BTreeMap<String, Value>, Vec<(String, Entry)>);

/// What formulas can see: the parameters and settings of the design, and the values that steps have given until now.
pub(crate) struct Scope<'a> {
    pub design: &'a Design,
    pub library: &'a Library,
    /// By the name of the step and the name of the value.
    pub given: &'a BTreeMap<(String, String), Quantity>,
}

impl Scope<'_> {
    /// The value of a formula. `open` holds what is being worked out, so that nothing needs itself.
    pub fn formula(&self, text: &str, open: &mut Vec<String>) -> Result<Quantity> {
        evaluate(text, &mut |name| self.name(name, open))
    }

    fn name(&self, name: &Name, open: &mut Vec<String>) -> Result<Quantity> {
        let shown = name.to_string();
        if let Some(first) = open.iter().position(|other| *other == shown) {
            let chain = open[first..].join(" > ");
            return Err(Error::refused(format!("a value needs itself: {chain} > {shown}")));
        }
        open.push(shown);
        let value = match &name.step {
            None => self.parameter(&name.name, open),
            Some(step) => self.of_step(step, &name.name, open),
        };
        open.pop();
        value
    }

    /// The value of a parameter in the variant that is chosen.
    pub fn parameter(&self, name: &str, open: &mut Vec<String>) -> Result<Quantity> {
        let parameter = self.design.parameters.iter().find(|parameter| parameter.name == name);
        let parameter = parameter.ok_or_else(|| Error::name(format!("there is no parameter {name}")))?;
        let formula = self.design.variants.says(&Varied::Parameter(name.into())).unwrap_or(&parameter.formula);
        self.formula(formula, open).map_err(|error| within(&format!("parameter {name}"), error))
    }

    fn of_step(&self, step: &str, key: &str, open: &mut Vec<String>) -> Result<Quantity> {
        if let Some(value) = self.given.get(&(step.to_string(), key.to_string())) {
            return Ok(*value);
        }
        let step = self.design.step(self.design.find(step)?)?;
        let missing = || Error::name(format!("the step {} gives no value {key}, or comes later", step.name));
        let operation = self.library.find(&step.operation)?;
        let setting = operation.setting(key).filter(|setting| setting.kind.is_formula()).ok_or_else(missing)?;
        let (value, unit) = self.size(step, setting, open)?;
        Ok(Quantity { value, ..unit })
    }

    /// What is written into a setting, in the variant that is chosen.
    fn written(&self, step: &Step, setting: &Setting) -> Option<Entry> {
        let varied = self.design.variants.says(&Varied::Setting(step.id, setting.key.clone()));
        let entry = varied.map(Entry::from).or_else(|| step.settings.get(&setting.key).cloned());
        entry.or_else(|| setting.default.clone())
    }

    /// Whether a step is on.
    pub fn is_on(&self, step: &Step) -> Result<bool> {
        let formula = self.design.variants.says(&Varied::IsOn(step.id));
        let formula = formula.or_else(|| Some(step.only_if.as_str()).filter(|formula| !formula.is_empty()));
        // The table says it for steps that are off, too
        if formula.is_none() || !step.is_on && self.design.variants.says(&Varied::IsOn(step.id)).is_none() {
            return Ok(step.is_on);
        }
        let value = self.formula(formula.unwrap_or("yes"), &mut Vec::new())?;
        if value.is_plain() { Ok(value.value != 0.0) } else { Err(Error::argument("a size is neither on nor off")) }
    }

    /// The number of a setting in millimetres or radians, and one of its unit.
    fn size(&self, step: &Step, setting: &Setting, open: &mut Vec<String>) -> Result<(f64, Quantity)> {
        let place = |error| within(&format!("setting {}", setting.key), error);
        let Some(entry) = self.written(step, setting) else {
            return Err(place(Error::argument("it has to be given")));
        };
        let Entry::Written(text) = entry else { return Err(place(Error::argument("it takes a formula"))) };
        self.counted(&text, setting, open).map_err(place)
    }

    fn counted(&self, text: &str, setting: &Setting, open: &mut Vec<String>) -> Result<(f64, Quantity)> {
        let one = match setting.kind {
            // The unit of a number is only a word for people, such as "teeth"
            Kind::Number | Kind::Count | Kind::Switch => Quantity::plain(1.0),
            _ => Quantity::of(1.0, &setting.unit)
                .ok_or_else(|| Error::argument(format!("there is no unit {}", setting.unit)))?,
        };
        let value = self.formula(text, open)?;
        let value = if value.is_plain() {
            value.value * one.value
        } else if value.is_like(&one) {
            value.value
        } else {
            return Err(Error::argument(format!(
                "{} is no {}",
                value.kind(),
                one.kind().trim_start_matches(['a', 'n', ' '])
            )));
        };
        let shown = value / one.value;
        // A limit in inches is not hit to the last digit
        let slack = |limit: f64| 1e-9 * limit.abs().max(1.0);
        if setting.low.is_some_and(|low| shown < low - slack(low))
            || setting.high.is_some_and(|high| shown > high + slack(high))
        {
            let limit = |limit: Option<f64>| limit.map_or("any".into(), |limit| limit.to_string());
            let (low, high, unit) = (limit(setting.low), limit(setting.high), &setting.unit);
            return Err(Error::argument(format!("{shown} {unit} is not between {low} and {high}")));
        }
        Ok((value, one))
    }

    /// The settings of a step, without the faces and edges: those have to be looked for in the bodies.
    pub fn settings(&self, step: &Step, operation: &Operation) -> Result<Worked> {
        if let Some(key) = step.settings.keys().find(|key| operation.setting(key).is_none()) {
            return Err(Error::name(format!("a step {} has no setting {key}", operation.key)));
        }
        let mut values = BTreeMap::new();
        let mut chosen = Vec::new();
        for setting in &operation.settings {
            let key = &setting.key;
            let place = |error| within(&format!("setting {key}"), error);
            let given = |what: &str| place(Error::argument(format!("it takes {what}")));
            if setting.kind.is_formula() {
                let (value, _) = self.size(step, setting, &mut Vec::new())?;
                let value = match setting.kind {
                    Kind::Count => {
                        let whole = value.round();
                        if (whole - value).abs() > 1e-9 || !(0.0..=1e9).contains(&whole) {
                            return Err(place(Error::argument(format!("{value} is no whole number from 0 up"))));
                        }
                        Value::Count(whole as u32)
                    }
                    Kind::Switch => Value::Switch(value != 0.0),
                    _ => Value::Number(value),
                };
                values.insert(key.clone(), value);
                continue;
            }
            let entry = self.written(step, setting).ok_or_else(|| place(Error::argument("it has to be given")))?;
            let value = match (&setting.kind, entry) {
                (Kind::Text | Kind::New, Entry::Written(text)) => Value::Text(text),
                (Kind::Choice(words), Entry::Written(word)) => {
                    if !words.contains(&word) {
                        return Err(given(&format!("one of {}, not {word}", words.join(", "))));
                    }
                    Value::Text(word)
                }
                (Kind::Body(_) | Kind::Bodies(_) | Kind::Sketches, Entry::Written(name)) => {
                    Value::Names(if name.is_empty() { Vec::new() } else { vec![name] })
                }
                (Kind::Body(_) | Kind::Bodies(_) | Kind::Sketches, Entry::Names(names)) => {
                    if let Some(twice) = (1..names.len()).find(|i| names[..*i].contains(&names[*i])) {
                        return Err(place(Error::argument(format!("{} is there twice", names[twice]))));
                    }
                    Value::Names(names)
                }
                (Kind::Elsewhere, Entry::Written(name)) => {
                    Value::Names(if name.is_empty() { Vec::new() } else { vec![name] })
                }
                (Kind::Elsewhere, Entry::Names(names)) => Value::Names(names),
                (Kind::Table(columns), Entry::Rows(rows)) => {
                    let one = |row: &crate::Row| Ok((row.key, self.cells(&row.cells, columns)?));
                    let lines = rows
                        .iter()
                        .map(|row| one(row).map_err(|error| place(within(&format!("line {}", row.key), error))));
                    Value::Rows(lines.collect::<Result<_>>()?)
                }
                (Kind::Faces, entry @ Entry::Faces(_)) | (Kind::Edges, entry @ Entry::Edges(_)) => {
                    chosen.push((key.clone(), entry));
                    continue;
                }
                (Kind::Faces | Kind::Edges, Entry::Written(text)) if text.is_empty() => {
                    let none = match setting.kind {
                        Kind::Faces => Entry::Faces(Vec::new()),
                        _ => Entry::Edges(Vec::new()),
                    };
                    chosen.push((key.clone(), none));
                    continue;
                }
                (Kind::Faces, _) => return Err(given("chosen faces")),
                (Kind::Edges, _) => return Err(given("chosen edges")),
                (Kind::Table(_), _) => return Err(given("the lines of a table")),
                (Kind::Body(_) | Kind::Bodies(_) | Kind::Sketches | Kind::Elsewhere, _) => return Err(given("names")),
                _ => return Err(given("a text")),
            };
            if let (Kind::Body(_), Value::Names(names)) = (&setting.kind, &value)
                && names.len() != 1
            {
                return Err(given("one body"));
            }
            values.insert(key.clone(), value);
        }
        Ok((values, chosen))
    }

    fn cells(&self, cells: &[String], columns: &[Column]) -> Result<Vec<f64>> {
        if cells.len() > columns.len() {
            return Err(Error::argument(format!("the table has only {} columns", columns.len())));
        }
        let one = |(i, column): (usize, &Column)| {
            let text = cells.get(i).filter(|cell| !cell.is_empty()).or(column.default.as_ref());
            let text = text.ok_or_else(|| Error::argument(format!("{} has to be given", column.name)))?;
            let setting = Setting::new(&column.name, &column.name, column.kind.clone());
            let (value, _) =
                self.counted(text, &setting, &mut Vec::new()).map_err(|error| within(&column.name, error))?;
            Ok(value)
        };
        columns.iter().enumerate().map(one).collect()
    }
}

/// The same error with the place where it came up.
pub(crate) fn within(place: &str, error: Error) -> Error {
    Error { text: format!("{place}: {}", error.text), ..error }
}
