// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::{class, numbers};
use crate::geometry::CM;
use crate::table::table;
use crate::table::{Class, call, call_class, get, get_set, number};
use crate::{App, BASE, Base, Error, Give, Item, Object, Result, Take, Value};
use design::{Entry, Input, Kind, ParameterId, Session, SketchId, Thing, Unit};

class!(
    /// A number in centimetres or radians, or a text with a unit that is worked out later.
    ValueInput: Base, VALUE_INPUT
);

pub static VALUE_INPUT: Class = table!(
    core,
    "ValueInput",
    Some(&BASE),
    &[
        call_class("createByReal", &["realValue"], |_, _, a| ValueInput::create_by_real(a.at(0)?).give()),
        call_class("createByString", &["stringValue"], |_, _, a| {
            ValueInput::create_by_string(&a.at::<String>(0)?).give()
        }),
        get("realValue", |o| ValueInput::of(o).real_value().give()),
        get("stringValue", |o| ValueInput::of(o).string_value().give()),
        get("valueType", |o| ValueInput::of(o).value_type().give()),
    ],
);

numbers!(
    /// What a `ValueInput` holds. Nothing here makes one with an object or a truth value.
    ValueTypes, VALUE_TYPES, core {
        StringValueType = 0,
        RealValueType = 1,
        ObjectValueType = 2,
        BooleanValueType = 3,
    }
);

impl ValueInput {
    /// A number, in centimetres or radians.
    pub fn create_by_real(real_value: f64) -> Result<ValueInput> {
        ValueInput::holding(real_value)
    }

    /// A text with a unit, like `5 mm`, or a formula with the names of parameters.
    pub fn create_by_string(string_value: &str) -> Result<ValueInput> {
        ValueInput::holding(string_value)
    }

    /// Whether it was made of a number or of a text.
    pub fn value_type(&self) -> Result<ValueTypes> {
        match self.field::<Value>("_value")? {
            Value::Number(_) => Ok(ValueTypes::RealValueType),
            Value::Text(_) => Ok(ValueTypes::StringValueType),
            _ => Err(self.strange()),
        }
    }

    /// The number as it was given: centimetres for a length, radians for an angle. Refused for a text, because what that
    /// is worth depends on the unit that it is used with.
    pub fn real_value(&self) -> Result<f64> {
        match self.field::<Value>("_value")? {
            Value::Number(value) => Ok(value),
            _ => Err(Error::refused("this value was given as a text, not as a number")),
        }
    }

    /// The text as it was given. Refused for a number.
    pub fn string_value(&self) -> Result<String> {
        match self.field::<Value>("_value")? {
            Value::Text(value) => Ok(value),
            _ => Err(Error::refused("this value was given as a number, not as a text")),
        }
    }

    fn holding(value: impl Give) -> Result<ValueInput> {
        let input = ValueInput::wrap(Base::free::<ValueInput>(Item::no_fields()));
        input.set_field("_value", value)?;
        Ok(input)
    }

    /// The length in millimetres. A number without a unit in a text is meant in the unit of the design.
    pub(crate) fn length(&self, app: &App) -> Result<f64> {
        match self.input(Unit::MM)? {
            Input::Value(value) => Ok(value),
            Input::Formula(text) => app.change(|session| session.evaluate_length(&text)),
        }
    }

    /// The angle in radians. A number without a unit in a text is meant in degrees.
    pub(crate) fn angle(&self, app: &App) -> Result<f64> {
        self.worked_out(app, Unit::DEG)
    }

    pub(crate) fn number(&self, app: &App) -> Result<f64> {
        self.worked_out(app, Unit::named("")?)
    }

    fn worked_out(&self, app: &App, unit: Unit) -> Result<f64> {
        match self.input(unit)? {
            Input::Value(value) => Ok(value),
            Input::Formula(text) => app.read(|session| session.evaluate(&text, unit)),
        }
    }

    fn input(&self, unit: Unit) -> Result<Input> {
        match self.field::<Value>("_value")? {
            Value::Number(value) => Ok(Input::Value(value * scale(unit))),
            Value::Text(text) => Ok(Input::Formula(text)),
            _ => Err(self.strange()),
        }
    }
}

/// How many millimetres, radians or pieces are 1 for a model.
fn scale(unit: Unit) -> f64 {
    if unit.kind == Kind::Length { CM } else { 1.0 }
}

class!(
    /// Works out lengths and angles that are written with units.
    UnitsManager: Base, UNITS_MANAGER
);

pub static UNITS_MANAGER: Class = table!(
    core,
    "UnitsManager",
    Some(&BASE),
    &[
        call("convert", &["valueInInputUnits", "inputUnits", "outputUnits"], |o, a| {
            UnitsManager::of(o).convert(a.at(0)?, &a.at::<String>(1)?, &a.at::<String>(2)?).give()
        }),
        call("evaluateExpression", &["expression", "units?"], |o, a| {
            UnitsManager::of(o).evaluate_expression(&a.at::<String>(0)?, a.option::<String>(1)?.as_deref()).give()
        }),
        get("defaultLengthUnits", |o| UnitsManager::of(o).default_length_units().give())
    ],
);

impl UnitsManager {
    /// A number of one unit in another, for example 1 `in` in `mm`.
    pub fn convert(&self, value_in_input_units: f64, input_units: &str, output_units: &str) -> Result<f64> {
        self.app()?.read(|_| design::convert(value_in_input_units, input_units, output_units))
    }

    /// What a formula is worth, in centimetres for a length and in radians for an angle. It may quote parameters of the
    /// design. `units` is the unit of a number without one; when it is left out, that of the design counts.
    pub fn evaluate_expression(&self, expression: &str, units: Option<&str>) -> Result<f64> {
        let app = self.app()?;
        let Some(units) = units else {
            return Ok(app.change(|session| session.evaluate_length(expression))? / CM);
        };
        app.read(|session| {
            let unit = Unit::named(units)?;
            Ok(session.evaluate(expression, unit)? / scale(unit))
        })
    }
}

class!(Parameter: Base, PARAMETER);

pub static PARAMETER: Class = table!(
    fusion,
    "Parameter",
    Some(&BASE),
    &[
        get_set(
            "comment",
            |o| Parameter::of(o).comment().give(),
            |o, a| Parameter::of(o).set_comment(&a.at::<String>(0)?),
        ),
        get_set(
            "expression",
            |o| Parameter::of(o).expression().give(),
            |o, a| Parameter::of(o).set_expression(&a.at::<String>(0)?),
        ),
        get_set("value", |o| Parameter::of(o).value().give(), |o, a| Parameter::of(o).set_value(a.at(0)?)),
    ],
);

impl Parameter {
    fn id(&self) -> Result<ParameterId> {
        match self.item() {
            Item::Parameter(id) => Ok(*id),
            _ => Err(self.strange()),
        }
    }

    /// In centimetres or radians.
    pub fn value(&self) -> Result<f64> {
        let id = self.id()?;
        self.app()?.read(|session| Ok(session.parameter_value(id)? / scale(session.parameter(id)?.unit)))
    }

    /// Sets its number, in centimetres or radians.
    pub fn set_value(&self, value: f64) -> Result<()> {
        let id = self.id()?;
        let unit = self.app()?.read(|session| Ok(session.parameter(id)?.unit))?;
        self.set(Input::Value(value * scale(unit)))
    }

    /// As it was typed, for example `2 mm * count`.
    pub fn expression(&self) -> Result<String> {
        let id = self.id()?;
        self.app()?.read(|session| session.parameter_text(id))
    }

    /// Sets its text, like `2 * width`.
    pub fn set_expression(&self, expression: &str) -> Result<()> {
        self.set(Input::Formula(expression.to_string()))
    }

    /// Fusion builds everything again that uses the parameter. Here only sketches follow, so a change is missing once
    /// anything else may use it.
    fn set(&self, input: Input) -> Result<()> {
        let id = self.id()?;
        self.app()?.change(|session| {
            let (unit, of_a_sketch) = session.parameter(id).map(|own| (own.unit, own.sketch.is_some()))?;
            let value = match &input {
                Input::Value(value) => *value,
                // A dimension has the unit of the document, any other parameter the one that it was given.
                Input::Formula(text) if of_a_sketch && unit == session.length_unit => session.evaluate_length(text)?,
                Input::Formula(text) => session.evaluate(text, unit)?,
            };
            if value != session.parameter_value(id)? && is_built_on(session, id)? {
                return Err(Error::missing("changing a parameter after something was built with it", "fusion"));
            }
            session.set_parameter(id, input)
        })
    }

    /// What somebody wrote about it.
    pub fn comment(&self) -> Result<String> {
        let id = self.id()?;
        self.app()?.read(|session| Ok(session.parameter(id)?.comment.clone()))
    }

    /// Sets what somebody wrote about it.
    pub fn set_comment(&self, comment: &str) -> Result<()> {
        let id = self.id()?;
        self.app()?.change(|session| {
            session.parameter_mut(id)?.comment = comment.to_string();
            Ok(())
        })
    }
}

/// Whether something other than a sketch may depend on a parameter. The history does not tell what a step has used, so
/// this is every step after the first sketch that the parameter moves, and any step for one that the model added.
fn is_built_on(session: &Session, id: ParameterId) -> Result<bool> {
    let moved = moved_by(session, id)?;
    let of_the_model = session.parameter(id)?.sketch.is_none();
    let is_later =
        |entry: &Entry| of_the_model || matches!(entry.thing, Thing::Sketch(sketch) if moved.contains(&sketch));
    let later = session.history().iter().skip_while(|entry| !is_later(entry));
    Ok(later.into_iter().any(|entry| !matches!(entry.thing, Thing::Sketch(_) | Thing::Occurrence(_))))
}

/// The sketches that follow when a parameter changes, through formulas too. All dimensions of such a sketch count as
/// changed, because those that only measure change with it.
fn moved_by(session: &Session, id: ParameterId) -> Result<Vec<SketchId>> {
    let (mut moved, mut changed) = (Vec::new(), vec![id]);
    loop {
        let count = changed.len();
        for user in session.user_parameters() {
            if !changed.contains(&user) && mentions(session, user, &changed)? {
                changed.push(user);
            }
        }
        for entry in session.history() {
            let Thing::Sketch(sketch) = entry.thing else { continue };
            if moved.contains(&sketch) {
                continue;
            }
            let own: Vec<_> =
                session.sketch(sketch)?.rules.dimensions.iter().flatten().map(|own| own.parameter).collect();
            for parameter in &own {
                if changed.contains(parameter) || mentions(session, *parameter, &changed)? {
                    moved.push(sketch);
                    changed.extend(&own);
                    break;
                }
            }
        }
        if changed.len() == count {
            return Ok(moved);
        }
    }
}

/// Whether the formula of a parameter names one of the others.
fn mentions(session: &Session, id: ParameterId, others: &[ParameterId]) -> Result<bool> {
    let text = session.parameter_text(id)?;
    let mut words = text.split(|c: char| !c.is_alphanumeric() && c != '_');
    Ok(words.any(|word| session.parameter_named(word).is_some_and(|named| others.contains(&named))))
}

class!(
    /// The number behind one dimension or one feature.
    ModelParameter: Parameter, MODEL_PARAMETER
);

pub static MODEL_PARAMETER: Class = table!(fusion, "ModelParameter", Some(&PARAMETER), &[]);

class!(
    /// A parameter that the model made itself.
    UserParameter: Parameter, USER_PARAMETER
);

pub static USER_PARAMETER: Class = table!(fusion, "UserParameter", Some(&PARAMETER), &[]);

class!(UserParameters: Base, USER_PARAMETERS);

pub static USER_PARAMETERS: Class = table!(
    fusion,
    "UserParameters",
    Some(&BASE),
    &[
        call("add", &["name", "value", "units", "comment"], |o, a| {
            UserParameters::of(o).add(&a.at::<String>(0)?, &a.at(1)?, &a.at::<String>(2)?, &a.at::<String>(3)?).give()
        }),
        call("itemByName", &["name"], |o, a| UserParameters::of(o).item_by_name(&a.at::<String>(0)?).give()),
    ],
);

impl UserParameters {
    /// `units` says how to read a number without a unit; `''` stands for a count.
    pub fn add(&self, name: &str, value: &ValueInput, units: &str, comment: &str) -> Result<UserParameter> {
        let unit = self.app()?.read(|_| Unit::named(units))?;
        let input = value.input(unit)?;
        let id = self.app()?.change(|session| session.add_parameter(name, input, unit, comment))?;
        self.whole::<UserParameters>()?.other(Item::Parameter(id))
    }

    /// The one with this name, if there is one.
    pub fn item_by_name(&self, name: &str) -> Result<Option<UserParameter>> {
        let found = self.app()?.read(|session| {
            let named = |id: &ParameterId| session.parameter(*id).is_ok_and(|parameter| parameter.name == name);
            Ok(session.user_parameters().into_iter().find(named))
        })?;
        found.map(|id| self.other(Item::Parameter(id))).transpose()
    }
}
