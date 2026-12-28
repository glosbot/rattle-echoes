// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What every object of Fusion has, and how its classes are declared.

use crate::calls::pass::Answer;
use crate::calls::{Ask, Host, How};
use crate::{Place, Result, Stop};
use fusion::{Base, Value};
use std::fmt;
use std::rc::Rc;

/// Any object of Fusion, together with the one who answers for it. A copy stands for the same object.
#[derive(Clone)]
pub struct Thing {
    base: Base,
    host: Rc<dyn Host>,
}

/// Two are equal when they stand for the same object of Fusion.
impl PartialEq for Thing {
    fn eq(&self, other: &Thing) -> bool {
        self.base == other.base
    }
}

impl fmt::Debug for Thing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.base.fmt(f)
    }
}

impl Thing {
    /// An object that somebody else got from Fusion. This is how a build begins: with the root component.
    pub fn new(base: Base, host: Rc<dyn Host>) -> Thing {
        Thing { base, host }
    }

    /// Another object with the same host.
    pub fn other(&self, base: Base) -> Thing {
        Thing { base, host: Rc::clone(&self.host) }
    }

    /// The object as `fusion` knows it.
    pub fn base(&self) -> &Base {
        &self.base
    }

    /// `object.isValid`: false once it was deleted.
    #[track_caller]
    pub fn is_valid(&self) -> Result<bool> {
        self.ask(How::Read, "Base", "isValid", Vec::new(), Place::here())
    }

    /// `object.objectType`, for example `adsk::fusion::BRepBody`.
    #[track_caller]
    pub fn object_type(&self) -> Result<String> {
        self.ask(How::Read, "Base", "objectType", Vec::new(), Place::here())
    }

    /// Any call; the functions of all classes end here. For a static function the object only says who answers.
    pub fn ask<A: Answer>(
        &self,
        how: How,
        class: &'static str,
        name: &'static str,
        mut values: Vec<Value>,
        place: Place,
    ) -> Result<A> {
        // Python leaves out what it does not want to say.
        while how != How::Set && values.last() == Some(&Value::None) {
            values.pop();
        }
        let object = (how != How::Make).then_some(&self.base);
        let answer = self.host.ask(&Ask { how, object, class, name, values: &values, place })?;
        A::take(answer, self).map_err(|stop| Stop { text: format!("{class}.{name}: {}", stop.text), ..stop })
    }
}

/// A class of Fusion.
pub trait Class: Sized {
    /// As Fusion spells it.
    const NAME: &'static str;

    /// Takes an object for one of this class without looking.
    fn wrap(thing: Thing) -> Self;

    /// The object without its class.
    fn thing(&self) -> &Thing;
}

impl Class for Thing {
    const NAME: &'static str = "Base";

    fn wrap(thing: Thing) -> Thing {
        thing
    }

    fn thing(&self) -> &Thing {
        self
    }
}

/// Declares classes of Fusion with the names that a design uses. Each class has the names of the one behind the colon
/// too.
///
/// ```text
/// classes! {
///     /// The sketches of a component.
///     Sketches: Thing {
///         read count "count" -> usize;
///         call add "add"(planar_entity: &dyn Pass) -> Sketch;
///     }
/// }
/// ```
///
/// The word before the name says how it is used: `read` for a property, `set` for giving it a value, `call` for a
/// function, `make` for a function of the class itself, `each` for walking through a list. The text is Fusion's name.
/// Parameters have Fusion's names, too; `tests/names.rs` compares everything with the tables of `fusion`. Optional ones at
/// the end that no design gives are left out here. Who needs one adds a second row with another function name.
macro_rules! classes {
    ($($(#[$doc:meta])* $class:ident: $parent:ident { $($rows:tt)* })*) => {$(
        #[doc = concat!("Fusion's class `", stringify!($class), "`.")]
        #[doc = ""]
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $class($parent);

        impl std::ops::Deref for $class {
            type Target = $parent;
            fn deref(&self) -> &$parent {
                &self.0
            }
        }

        impl $crate::calls::Class for $class {
            const NAME: &'static str = stringify!($class);
            fn wrap(thing: $crate::calls::Thing) -> $class {
                $class(<$parent as $crate::calls::Class>::wrap(thing))
            }
            fn thing(&self) -> &$crate::calls::Thing {
                $crate::calls::Class::thing(&self.0)
            }
        }

        impl $crate::calls::Pass for $class {
            fn pass(&self) -> $crate::Result<fusion::Value> {
                $crate::calls::Class::thing(self).pass()
            }
        }

        impl $crate::calls::Answer for $class {
            fn take(value: fusion::Value, near: &$crate::calls::Thing) -> $crate::Result<$class> {
                Ok(<$class as $crate::calls::Class>::wrap($crate::calls::Answer::take(value, near)?))
            }
        }

        impl $class {
            /// `Class.cast(object)`: the object as one of this class, or None when it is of another.
            #[track_caller]
            pub fn cast(object: &$crate::calls::Thing) -> $crate::Result<Option<$class>> {
                let values = vec![$crate::calls::Pass::pass(object)?];
                object.ask($crate::calls::How::Make, stringify!($class), "cast", values, $crate::Place::here())
            }
        }

        $crate::calls::names! { $class { $($rows)* } }
    )*};
}
pub(crate) use classes;

/// The functions of one class, from its rows in `classes!`.
macro_rules! names {
    ($($class:ident {
        $($(#[$doc:meta])* $how:ident $function:ident $name:literal
            $(($($parameter:ident: $type:ty),* $(,)?))? $(-> $answer:ty)?;)*
    })*) => {$(
        impl $class {$(
            $crate::calls::name! {
                $how $class $function $name ($($($parameter: $type),*)?) ($($answer)?) $(#[$doc])*
            }
        )*}
    )*};
}
pub(crate) use names;

/// One function of `names!`.
macro_rules! name {
    (make $class:ident $function:ident $name:literal ($($parameter:ident: $type:ty),*) ($($answer:ty)?)
        $(#[$doc:meta])*) => {
        #[doc = concat!("`", stringify!($class), ".", $name, "`")]
        #[doc = ""]
        $(#[$doc])*
        #[track_caller]
        #[allow(unused_parens)] // around the answer's type
        pub fn $function(near: &$crate::calls::Thing, $($parameter: $type),*) -> $crate::Result<($($answer)?)> {
            let values = vec![$($crate::calls::Pass::pass(&$parameter)?),*];
            near.ask($crate::calls::How::Make, stringify!($class), $name, values, $crate::Place::here())
        }
    };
    ($how:ident $class:ident $function:ident $name:literal ($($parameter:ident: $type:ty),*) ($($answer:ty)?)
        $(#[$doc:meta])*) => {
        #[doc = concat!("`", stringify!($class), ".", $name, "`")]
        #[doc = ""]
        $(#[$doc])*
        #[track_caller]
        #[allow(unused_parens)] // around the answer's type
        pub fn $function(&self, $($parameter: $type),*) -> $crate::Result<($($answer)?)> {
            let values = vec![$($crate::calls::Pass::pass(&$parameter)?),*];
            let how = $crate::calls::how!($how);
            $crate::calls::Class::thing(self).ask(how, stringify!($class), $name, values, $crate::Place::here())
        }
    };
}
pub(crate) use name;

/// The word that starts a row of `names!`.
macro_rules! how {
    (read) => {
        $crate::calls::How::Read
    };
    (set) => {
        $crate::calls::How::Set
    };
    (call) => {
        $crate::calls::How::Call
    };
    (each) => {
        $crate::calls::How::Each
    };
}
pub(crate) use how;
