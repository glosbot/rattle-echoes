// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::{Base, Object};
use num::{Error, Result};

/// What goes into and comes out of a function that is called by name.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Nothing: it was not given, or there is none.
    None,
    /// Yes or no.
    Bool(bool),
    /// Values of enumerations are whole numbers too, as in Fusion's Python.
    Int(i64),
    /// A number.
    Number(f64),
    /// A text.
    Text(String),
    /// Several values.
    List(Vec<Value>),
    /// Several values that belong together, like the answer of a function that gives two.
    Tuple(Vec<Value>),
    /// An object of the design, a point, a list and the like.
    Object(Base),
}

impl Value {
    /// Its type in the words of a Python message.
    pub fn kind(&self) -> &'static str {
        match self {
            Value::None => "None",
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Number(_) => "float",
            Value::Text(_) => "str",
            Value::List(_) => "list",
            Value::Tuple(_) => "tuple",
            Value::Object(object) => object.class().name,
        }
    }
}

/// The arguments of one call, in the order of the function's parameters. `None` was not given.
pub struct Args<'a>(pub Vec<Option<&'a Value>>);

impl Args<'_> {
    /// The argument at this place. One that was not given counts as `None`.
    pub fn at<T: Take>(&self, index: usize) -> Result<T> {
        T::take(self.0.get(index).copied().flatten().unwrap_or(&Value::None))
    }

    /// `None` when it was not given, or given as None.
    pub fn option<T: Take>(&self, index: usize) -> Result<Option<T>> {
        self.at(index)
    }

    /// The argument at this place, or this when it was not given.
    pub fn or<T: Take>(&self, index: usize, default: T) -> Result<T> {
        Ok(self.option(index)?.unwrap_or(default))
    }
}

/// Types that can be read from a value. Another type than the asked one is an error, except where Fusion accepts it.
pub trait Take: Sized {
    /// Reads it from the value.
    fn take(value: &Value) -> Result<Self>;
}

fn wrong<T>(wanted: &str, value: &Value) -> Result<T> {
    Err(Error::argument(format!("{wanted} is needed here, not {}", value.kind())))
}

impl<T: Object> Take for T {
    fn take(value: &Value) -> Result<T> {
        match value {
            Value::Object(object) => match T::cast(object) {
                Some(object) => Ok(object),
                None => wrong(T::class().name, value),
            },
            _ => wrong(T::class().name, value),
        }
    }
}

impl<T: Take> Take for Option<T> {
    fn take(value: &Value) -> Result<Option<T>> {
        if *value == Value::None { Ok(None) } else { T::take(value).map(Some) }
    }
}

impl<A: Take, B: Take> Take for (A, B) {
    fn take(value: &Value) -> Result<(A, B)> {
        match value {
            Value::Tuple(items) if items.len() == 2 => Ok((A::take(&items[0])?, B::take(&items[1])?)),
            _ => wrong("a tuple of two", value),
        }
    }
}

impl Take for Value {
    fn take(value: &Value) -> Result<Value> {
        Ok(value.clone())
    }
}

impl Take for bool {
    fn take(value: &Value) -> Result<bool> {
        match value {
            Value::Bool(b) => Ok(*b),
            Value::Int(i) => Ok(*i != 0),
            _ => wrong("bool", value),
        }
    }
}

impl Take for i64 {
    fn take(value: &Value) -> Result<i64> {
        match value {
            Value::Int(i) => Ok(*i),
            Value::Bool(b) => Ok(i64::from(*b)),
            _ => wrong("int", value),
        }
    }
}

impl Take for f64 {
    fn take(value: &Value) -> Result<f64> {
        match value {
            Value::Number(n) => Ok(*n),
            Value::Int(i) => Ok(*i as f64),
            Value::Bool(b) => Ok(f64::from(*b)),
            _ => wrong("float", value),
        }
    }
}

impl Take for String {
    fn take(value: &Value) -> Result<String> {
        match value {
            Value::Text(text) => Ok(text.clone()),
            _ => wrong("str", value),
        }
    }
}

/// Only a plain list. Fusion refuses an `ObjectCollection` where it asks for a list, and so does this.
impl<T: Take> Take for Vec<T> {
    fn take(value: &Value) -> Result<Vec<T>> {
        match value {
            Value::List(items) | Value::Tuple(items) => items.iter().map(T::take).collect(),
            _ => wrong("list", value),
        }
    }
}

/// Types that can be turned into a value. A result gives its value or its error, so a row of a table can end with
/// `.give()`.
pub trait Give {
    /// Makes a value of it.
    fn give(self) -> Result<Value>;
}

impl<T: Give> Give for Result<T> {
    fn give(self) -> Result<Value> {
        self?.give()
    }
}

impl<T: Object> Give for T {
    fn give(self) -> Result<Value> {
        Ok(Value::Object(self.base().clone()))
    }
}

impl<T: Give> Give for Option<T> {
    fn give(self) -> Result<Value> {
        self.map_or(Ok(Value::None), T::give)
    }
}

impl<T: Give> Give for Vec<T> {
    fn give(self) -> Result<Value> {
        Ok(Value::List(self.into_iter().map(T::give).collect::<Result<_>>()?))
    }
}

impl<A: Give, B: Give> Give for (A, B) {
    fn give(self) -> Result<Value> {
        Ok(Value::Tuple(vec![self.0.give()?, self.1.give()?]))
    }
}

impl<A: Give, B: Give, C: Give> Give for (A, B, C) {
    fn give(self) -> Result<Value> {
        Ok(Value::Tuple(vec![self.0.give()?, self.1.give()?, self.2.give()?]))
    }
}

impl Give for Value {
    fn give(self) -> Result<Value> {
        Ok(self)
    }
}

impl Give for () {
    fn give(self) -> Result<Value> {
        Ok(Value::None)
    }
}

impl Give for bool {
    fn give(self) -> Result<Value> {
        Ok(Value::Bool(self))
    }
}

impl Give for i64 {
    fn give(self) -> Result<Value> {
        Ok(Value::Int(self))
    }
}

impl Give for usize {
    fn give(self) -> Result<Value> {
        Ok(Value::Int(self as i64))
    }
}

impl Give for f64 {
    fn give(self) -> Result<Value> {
        Ok(Value::Number(self))
    }
}

impl Give for String {
    fn give(self) -> Result<Value> {
        Ok(Value::Text(self))
    }
}

impl Give for &str {
    fn give(self) -> Result<Value> {
        Ok(Value::Text(self.to_string()))
    }
}
