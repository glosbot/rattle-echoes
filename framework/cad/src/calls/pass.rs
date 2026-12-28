// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! From the types of a design to the values of a call, and back.

use crate::calls::Thing;
use crate::{Result, Stop};
use fusion::{Take, Value};

/// What can be given to Fusion. A parameter of the type `&dyn Pass` takes any object, for example a plane or a face.
pub trait Pass {
    /// The value for the call.
    fn pass(&self) -> Result<Value>;
}

/// What can come back from Fusion.
pub trait Answer: Sized {
    /// Reads the answer. `near` is the object that was asked, and objects in the answer get its host.
    fn take(value: Value, near: &Thing) -> Result<Self>;
}

impl Pass for Thing {
    fn pass(&self) -> Result<Value> {
        Ok(Value::Object(self.base().clone()))
    }
}

impl Answer for Thing {
    fn take(value: Value, near: &Thing) -> Result<Thing> {
        match value {
            Value::Object(base) => Ok(near.other(base)),
            other => Err(Stop::new("TypeError", format!("an object was expected here, not {}", other.kind()))),
        }
    }
}

impl Answer for () {
    fn take(_value: Value, _near: &Thing) -> Result<()> {
        Ok(())
    }
}

impl Answer for usize {
    fn take(value: Value, _near: &Thing) -> Result<usize> {
        let number = <i64 as Take>::take(&value)?;
        usize::try_from(number).map_err(|_| Stop::value(format!("{number} is no count")))
    }
}

impl Pass for usize {
    fn pass(&self) -> Result<Value> {
        Ok(Value::Int(*self as i64))
    }
}

impl<T: Answer> Answer for Option<T> {
    fn take(value: Value, near: &Thing) -> Result<Option<T>> {
        if value == Value::None { Ok(None) } else { T::take(value, near).map(Some) }
    }
}

impl<T: Answer> Answer for Vec<T> {
    fn take(value: Value, near: &Thing) -> Result<Vec<T>> {
        match value {
            Value::List(items) | Value::Tuple(items) => items.into_iter().map(|item| T::take(item, near)).collect(),
            other => Err(Stop::new("TypeError", format!("a list was expected here, not {}", other.kind()))),
        }
    }
}

impl<A: Answer, B: Answer> Answer for (A, B) {
    fn take(value: Value, near: &Thing) -> Result<(A, B)> {
        let [a, b] = parts(value)?;
        Ok((A::take(a, near)?, B::take(b, near)?))
    }
}

impl<A: Answer, B: Answer, C: Answer> Answer for (A, B, C) {
    fn take(value: Value, near: &Thing) -> Result<(A, B, C)> {
        let [a, b, c] = parts(value)?;
        Ok((A::take(a, near)?, B::take(b, near)?, C::take(c, near)?))
    }
}

/// The parts of a tuple.
fn parts<const N: usize>(value: Value) -> Result<[Value; N]> {
    let (Value::Tuple(items) | Value::List(items)) = value else {
        return Err(Stop::new("TypeError", format!("{N} answers were expected here, not {}", value.kind())));
    };
    let count = items.len();
    items.try_into().map_err(|_| Stop::new("TypeError", format!("{N} answers were expected here, not {count}")))
}

impl Pass for &str {
    fn pass(&self) -> Result<Value> {
        Ok(Value::Text((*self).to_string()))
    }
}

impl Pass for &dyn Pass {
    fn pass(&self) -> Result<Value> {
        (**self).pass()
    }
}

impl<T: Pass> Pass for &T {
    fn pass(&self) -> Result<Value> {
        (**self).pass()
    }
}

impl<T: Pass> Pass for Option<T> {
    fn pass(&self) -> Result<Value> {
        self.as_ref().map_or(Ok(Value::None), Pass::pass)
    }
}

impl<T: Pass> Pass for &[T] {
    fn pass(&self) -> Result<Value> {
        self.iter().map(Pass::pass).collect::<Result<_>>().map(Value::List)
    }
}
