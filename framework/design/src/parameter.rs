// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The named numbers of a design: those that a model adds itself, and one for every dimension.

use crate::formula::{Kind, Unit, evaluate, short};
use crate::{Session, SketchId};
use num::{Error, Result};

/// The number of a parameter. It is never given to another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ParameterId(pub u32);

/// A named number. `Session::parameter_value` works it out.
#[derive(Clone, Debug)]
pub struct ParameterNode {
    /// No two parameters have the same name.
    pub name: String,
    /// How a number without a unit is meant in its formula.
    pub unit: Unit,
    /// Free text.
    pub comment: String,
    /// The sketch whose dimension it is, or none for a parameter that the model added.
    pub sketch: Option<SketchId>,
    /// False once it was deleted.
    pub alive: bool,
    pub(crate) input: Input,
}

/// What a parameter was set to.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// In millimetres or radians, or a plain number.
    Value(f64),
    /// A text such as `2 mm + wall`, see `Session::evaluate`.
    Formula(String),
}

impl Session {
    /// A parameter, unless it was deleted.
    pub fn parameter(&self, id: ParameterId) -> Result<&ParameterNode> {
        match self.parameters.get(id.0 as usize) {
            Some(parameter) if parameter.alive => Ok(parameter),
            Some(_) => Err(Error::refused("the parameter is no longer valid")),
            None => Err(Error::broken("there is no such parameter")),
        }
    }

    /// The same to change its comment.
    pub fn parameter_mut(&mut self, id: ParameterId) -> Result<&mut ParameterNode> {
        self.parameter(id)?;
        Ok(&mut self.parameters[id.0 as usize])
    }

    /// Those that the model added, in order.
    pub fn user_parameters(&self) -> Vec<ParameterId> {
        self.parameter_ids().filter(|id| self.parameters[id.0 as usize].sketch.is_none()).collect()
    }

    /// Finds the parameter of a dimension too.
    pub fn parameter_named(&self, name: &str) -> Option<ParameterId> {
        self.parameter_ids().find(|id| self.parameters[id.0 as usize].name == name)
    }

    fn parameter_ids(&self) -> impl Iterator<Item = ParameterId> + '_ {
        (0..self.parameters.len() as u32).map(ParameterId).filter(|id| self.parameters[id.0 as usize].alive)
    }

    /// Refused when the name is taken or the formula has no value.
    pub fn add_parameter(&mut self, name: &str, input: Input, unit: Unit, comment: &str) -> Result<ParameterId> {
        if self.parameter_named(name).is_some() {
            return Err(Error::refused(format!("a parameter named '{name}' already exists")));
        }
        self.put_parameter(name.to_string(), input, unit, comment, None)
    }

    /// The parameter of a new dimension: `d1`, `d2`, ... through the whole design.
    pub fn add_dimension_parameter(&mut self, sketch: SketchId, value: f64, unit: Unit) -> Result<ParameterId> {
        self.sketch(sketch)?;
        let mut number = 1 + self.parameters.iter().filter(|p| p.sketch.is_some()).count();
        while self.parameter_named(&format!("d{number}")).is_some() {
            number += 1;
        }
        self.put_parameter(format!("d{number}"), Input::Value(value), unit, "", Some(sketch))
    }

    fn put_parameter(
        &mut self,
        name: String,
        input: Input,
        unit: Unit,
        comment: &str,
        sketch: Option<SketchId>,
    ) -> Result<ParameterId> {
        self.work_out(&input, unit, &[])?;
        let id = ParameterId(self.parameters.len() as u32);
        self.parameters.push(ParameterNode { name, unit, comment: comment.to_string(), sketch, alive: true, input });
        Ok(id)
    }

    /// In millimetres or radians, or a plain number. A formula is worked out each time, so it follows the parameters in
    /// it; a driven dimension follows its sketch.
    pub fn parameter_value(&self, id: ParameterId) -> Result<f64> {
        self.value_within(id, &[id])
    }

    /// The formula as it was written, or the value with its unit.
    pub fn parameter_text(&self, id: ParameterId) -> Result<String> {
        let parameter = self.parameter(id)?;
        if let Input::Formula(text) = &parameter.input {
            return Ok(text.clone());
        }
        let value = self.parameter_value(id)?;
        Ok(format!("{} {}", short(value / parameter.unit.size), parameter.unit.name).trim_end().to_string())
    }

    /// Moves the sketches whose dimensions use it; what was built from them does not follow by itself. Refused, with
    /// everything as it was, when the formula has no value or depends on this parameter, when a sketch cannot be solved
    /// with it, and for a driven dimension, which only tells a size.
    pub fn set_parameter(&mut self, id: ParameterId, input: Input) -> Result<()> {
        if self.driven_size(id).is_some() {
            return Err(Error::refused("a driven dimension only tells a size"));
        }
        self.change_input(id, input)
    }

    /// The same without moving anything.
    pub(crate) fn put_input(&mut self, id: ParameterId, input: Input) -> Result<()> {
        let unit = self.parameter(id)?.unit;
        self.work_out(&input, unit, &[id])?;
        self.parameter_mut(id)?.input = input;
        Ok(())
    }

    /// Refused while a formula uses it, and for the parameter of a dimension, which goes with its sketch.
    pub fn delete_parameter(&mut self, id: ParameterId) -> Result<()> {
        if self.parameter(id)?.sketch.is_some() {
            return Err(Error::refused("the parameter of a dimension cannot be deleted"));
        }
        if let Some(user) = self.take_parameters(&[id]) {
            let name = &self.parameter(id)?.name;
            return Err(Error::refused(format!("the parameter {name} cannot be deleted: {user} uses it")));
        }
        Ok(())
    }

    /// Deletes the parameters of the dimensions of these sketches.
    pub(crate) fn forget_dimensions(&mut self, sketches: &[SketchId]) -> Result<()> {
        let own =
            |id: &SketchId| self.sketches[id.0 as usize].rules.dimensions.iter().flatten().map(|own| own.parameter);
        let gone: Vec<ParameterId> = sketches.iter().flat_map(own).collect();
        match self.take_parameters(&gone) {
            Some(user) => Err(Error::missing(
                &format!("deleting a sketch while the parameter {user} uses its dimensions"),
                "design",
            )),
            None => Ok(()),
        }
    }

    /// Deletes parameters, unless the formula of another one needs them: then all stay, and the answer is its name.
    pub(crate) fn take_parameters(&mut self, gone: &[ParameterId]) -> Option<String> {
        if gone.is_empty() {
            return None;
        }
        let good = |id: &ParameterId| !gone.contains(id) && self.parameter_value(*id).is_ok();
        let others: Vec<ParameterId> = self.parameter_ids().filter(good).collect();
        gone.iter().for_each(|id| self.parameters[id.0 as usize].alive = false);
        let user = others.into_iter().find(|id| self.parameter_value(*id).is_err())?;
        gone.iter().for_each(|id| self.parameters[id.0 as usize].alive = true);
        Some(self.parameters[user.0 as usize].name.clone())
    }

    /// Works out a text such as `2 mm + wall`. The answer is in millimetres or radians, or a plain number, as `unit`
    /// says; `Session::length_unit` is the one for lengths of the design.
    pub fn evaluate(&self, text: &str, unit: Unit) -> Result<f64> {
        self.work_out(&Input::Formula(text.to_string()), unit, &[])
    }

    /// Works out a text that gives a length, in millimetres. A number without a unit is meant in the unit of the design,
    /// and the report hears of it when that makes a difference.
    pub fn evaluate_length(&mut self, text: &str) -> Result<f64> {
        let value = self.evaluate(text, self.length_unit)?;
        // A formula whose numbers all have units gives the same length in every unit.
        if [Unit::MM, Unit::CM].iter().any(|other| self.evaluate(text, *other).ok() != Some(value)) {
            self.unit_decides("in which a number without a unit is meant");
        }
        Ok(value)
    }

    /// `within`: the parameters whose formulas are being worked out, this one too.
    fn value_within(&self, id: ParameterId, within: &[ParameterId]) -> Result<f64> {
        let parameter = self.parameter(id)?;
        self.driven_size(id).unwrap_or_else(|| self.work_out(&parameter.input, parameter.unit, within))
    }

    /// `within` as in `value_within`.
    fn work_out(&self, input: &Input, unit: Unit, within: &[ParameterId]) -> Result<f64> {
        let text = match input {
            Input::Value(value) if value.is_finite() => return Ok(*value),
            Input::Value(value) => return Err(Error::argument(format!("{value} is not a value"))),
            Input::Formula(text) => text,
        };
        let find = |name: &str| -> Result<Option<(f64, Kind)>> {
            let Some(id) = self.parameter_named(name) else { return Ok(None) };
            if within.contains(&id) {
                return Err(Error::refused(format!("the parameter {name} depends on itself")));
            }
            let within: Vec<ParameterId> = within.iter().copied().chain([id]).collect();
            Ok(Some((self.value_within(id, &within)?, self.parameter(id)?.unit.kind)))
        };
        evaluate(text, unit, &find)
    }
}
