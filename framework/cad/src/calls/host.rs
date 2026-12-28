// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The one door through which every call of a design goes.

use crate::calls::{Class as _, Component, Thing};
use crate::{Place, Result, Stop};
use fusion::table::{self, Class};
use fusion::{App, Base, Object, Value};
use std::rc::Rc;

/// How a call uses Fusion's interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// `object.name`
    Read,
    /// `object.name = value`
    Set,
    /// `object.name(values)`
    Call,
    /// `Class.name(values)`
    Make,
    /// `for item in object`
    Each,
}

/// One call of a design.
pub struct Ask<'a> {
    /// A property, a function, or something else.
    pub how: How,
    /// Whose property or function it is. None for `How::Make`.
    pub object: Option<&'a Base>,
    /// The class at which the name is declared. The object may be of a class below it.
    pub class: &'static str,
    /// As Fusion spells it.
    pub name: &'static str,
    /// The arguments in the order of Fusion's parameters. Those at the end that were left out are not there.
    pub values: &'a [Value],
    /// The line of the design. Inside a shared helper it is the line that called the helper.
    pub place: Place,
}

/// Who answers the calls of a design: the document of the crate `fusion`, or in a test whatever it brings.
pub trait Host {
    /// Does the call and gives its answer; None when Fusion answers nothing.
    fn ask(&self, ask: &Ask) -> Result<Value>;
}

impl Host for App {
    fn ask(&self, ask: &Ask) -> Result<Value> {
        let at = |stop: Stop| Stop { place: Some(ask.place.clone()), ..stop };
        answer(self, ask).map_err(|error| at(error.into()))
    }
}

impl Component {
    /// The root component of the document that is open in our own Fusion, where every design begins. This `App` answers
    /// its calls.
    pub fn root_of(app: &App) -> Result<Component> {
        Ok(Component::wrap(Thing::new(app.root()?.base().clone(), Rc::new(app.clone()))))
    }
}

/// What our own Fusion answers, with its own error. A `Stop` no longer tells a refusal from what is broken in us.
pub fn answer(app: &App, ask: &Ask) -> num::Result<Value> {
    let object = || ask.object.ok_or_else(|| num::Error::broken(format!("{}.{} has no object", ask.class, ask.name)));
    match ask.how {
        How::Read => table::get_property(object()?, ask.name),
        How::Set => {
            let value = ask.values.first().unwrap_or(&Value::None);
            table::set_property(object()?, ask.name, value).map(|()| Value::None)
        }
        How::Call => table::call_method(object()?, ask.name, ask.values, &[]),
        How::Make => table::call_static(app, class(ask.class)?, ask.name, ask.values, &[]),
        How::Each => {
            let object = object()?;
            let Value::Int(count) = table::get_property(object, "count")? else {
                return Err(num::Error::broken(format!("{}.count is no whole number", ask.class)));
            };
            let item = |index| table::call_method(object, "item", &[Value::Int(index)], &[]);
            (0..count).map(item).collect::<num::Result<_>>().map(Value::List)
        }
    }
}

fn class(name: &str) -> num::Result<&'static Class> {
    let found = ["core", "fusion", ""].iter().find_map(|module| table::class(module, name));
    found.ok_or_else(|| num::Error::name(format!("Fusion has no class '{name}'")))
}
