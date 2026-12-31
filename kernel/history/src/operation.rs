// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a kind of step is: its name, its settings and the function that does it. Those of this crate and those that a
//! program brings along are the same thing.

use crate::{Entry, Work};
use num::{Error, Result};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// The function of a step. It takes everything that it needs from the [`Work`] and gives everything back to it. The same
/// input has to give the same result: no clock, no random numbers, no file.
pub type Make = Arc<dyn Fn(&mut Work) -> Result<()> + Send + Sync>;

/// A kind of step.
#[derive(Clone)]
pub struct Operation {
    /// By this name steps and files know it. It never changes.
    pub key: String,
    /// What it does, in one sentence.
    pub about: String,
    /// Counts up when the function gives another result for the same settings: then all its steps are built again.
    pub version: u32,
    /// What it asks for, in the order in which a person sees it.
    pub settings: Vec<Setting>,
    /// Files keep the last result of its steps, for a program that does not have the function.
    pub keeps: bool,
    pub(crate) make: Doing,
}

/// Who does the step.
#[derive(Clone)]
pub(crate) enum Doing {
    Function(Make),
    /// Takes bodies out of another file: `linked` does it, because it needs the files.
    Linked,
    /// Its bodies came from outside, and the design keeps them.
    Given,
}

/// A setting of an operation.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    /// By this name formulas and files know it.
    pub key: String,
    /// What a person reads.
    pub name: String,
    /// What it takes.
    pub kind: Kind,
    /// What a plain number in it counts: "mm", "in", "deg", or nothing.
    pub unit: String,
    /// The lowest value, in `unit`.
    pub low: Option<f64>,
    /// The highest value, in `unit`.
    pub high: Option<f64>,
    /// What it is when nothing is written. Without one it has to be given.
    pub default: Option<Entry>,
}

/// What a setting takes.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A length.
    Length,
    /// An angle.
    Angle,
    /// A number without a unit.
    Number,
    /// A whole number, 0 or more.
    Count,
    /// Yes or no; a formula that gives 0 is no.
    Switch,
    /// One of some words.
    Choice(Vec<String>),
    /// Any text.
    Text,
    /// The name of a new body or sketch.
    New,
    /// A body that is there.
    Body(Use),
    /// Any number of bodies that are there.
    Bodies(Use),
    /// Any number of sketches that are there.
    Sketches,
    /// Names of bodies, sketches or values in another design, which gets them under the name in `prefix` and their own.
    Elsewhere,
    /// Faces of bodies.
    Faces,
    /// Edges of bodies.
    Edges,
    /// Lines with a number in each column.
    Table(Vec<Column>),
}

impl Kind {
    /// Whether a formula stands in it.
    pub fn is_formula(&self) -> bool {
        matches!(self, Kind::Length | Kind::Angle | Kind::Number | Kind::Count | Kind::Switch)
    }
}

/// What a step does with a body that it asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// It only looks at it.
    Read,
    /// It gives it a new shape.
    Change,
    /// It uses it up.
    Take,
}

/// A column of a table.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    /// What a person reads.
    pub name: String,
    /// `Length`, `Angle` or `Number`.
    pub kind: Kind,
    /// What a cell is that is not there. Without one it has to be given.
    pub default: Option<String>,
}

/// The kinds of steps that a program knows.
#[derive(Clone, Debug, Default)]
pub struct Library {
    all: BTreeMap<String, Operation>,
}

impl Operation {
    /// An operation without settings.
    pub fn new(key: &str, about: &str, make: impl Fn(&mut Work) -> Result<()> + Send + Sync + 'static) -> Operation {
        Operation {
            key: key.into(),
            about: about.into(),
            version: 1,
            settings: Vec::new(),
            keeps: false,
            make: Doing::Function(Arc::new(make)),
        }
    }

    /// The same with one setting more.
    pub fn with(mut self, setting: Setting) -> Operation {
        self.settings.push(setting);
        self
    }

    /// The setting with this key.
    pub fn setting(&self, key: &str) -> Option<&Setting> {
        self.settings.iter().find(|setting| setting.key == key)
    }
}

impl fmt::Debug for Operation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Operation {} {:?}", self.key, self.settings)
    }
}

impl Setting {
    /// A setting that has to be given, of any kind.
    pub fn new(key: &str, name: &str, kind: Kind) -> Setting {
        let unit = match kind {
            Kind::Length => "mm",
            Kind::Angle => "deg",
            _ => "",
        };
        Setting { key: key.into(), name: name.into(), kind, unit: unit.into(), low: None, high: None, default: None }
    }

    /// A length in millimetres.
    pub fn length(key: &str, name: &str, default: f64) -> Setting {
        Setting::new(key, name, Kind::Length).or(default)
    }

    /// An angle in degrees.
    pub fn angle(key: &str, name: &str, default: f64) -> Setting {
        Setting::new(key, name, Kind::Angle).or(default)
    }

    /// A number without a unit.
    pub fn number(key: &str, name: &str, default: f64) -> Setting {
        Setting::new(key, name, Kind::Number).or(default)
    }

    /// A whole number.
    pub fn count(key: &str, name: &str, default: u32) -> Setting {
        Setting::new(key, name, Kind::Count).or(default)
    }

    /// Yes or no.
    pub fn switch(key: &str, name: &str, default: bool) -> Setting {
        Setting::new(key, name, Kind::Switch).or(default)
    }

    /// One of some words; the first one counts when nothing is written.
    pub fn choice(key: &str, name: &str, words: &[&str]) -> Setting {
        let kind = Kind::Choice(words.iter().map(ToString::to_string).collect());
        Setting::new(key, name, kind).or(words.first().copied().unwrap_or(""))
    }

    /// The same with a default.
    pub fn or(mut self, default: impl Into<Entry>) -> Setting {
        self.default = Some(default.into());
        self
    }

    /// The same with a lowest and a highest value, in its unit.
    pub fn between(mut self, low: f64, high: f64) -> Setting {
        (self.low, self.high) = (Some(low), Some(high));
        self
    }

    /// The same with a lowest value, in its unit.
    pub fn from(mut self, low: f64) -> Setting {
        self.low = Some(low);
        self
    }

    /// The same with another unit for plain numbers, for the default and for the limits.
    pub fn in_unit(mut self, unit: &str) -> Setting {
        self.unit = unit.into();
        self
    }
}

impl Column {
    /// A column of lengths, in millimetres.
    pub fn length(name: &str) -> Column {
        Column { name: name.into(), kind: Kind::Length, default: None }
    }

    /// The same with a default.
    pub fn or(mut self, default: &str) -> Column {
        self.default = Some(default.into());
        self
    }
}

impl Library {
    /// The steps of this crate, see `steps`.
    pub fn standard() -> Library {
        let mut library = Library::default();
        for operation in crate::steps::all() {
            library.all.insert(operation.key.clone(), operation);
        }
        library
    }

    /// Takes in a kind of step. Refused when there is one with this key, two settings have one key, or a
    /// default lies outside its limits.
    pub fn add(&mut self, operation: Operation) -> Result<()> {
        if operation.key.is_empty() || self.all.contains_key(&operation.key) {
            return Err(Error::argument(format!("there is a kind of step {} already", operation.key)));
        }
        for (i, setting) in operation.settings.iter().enumerate() {
            if operation.settings[..i].iter().any(|other| other.key == setting.key) {
                return Err(Error::argument(format!("{}: two settings are called {}", operation.key, setting.key)));
            }
            if let Some(Entry::Written(text)) = &setting.default
                && let Ok(number) = text.parse::<f64>()
                && (setting.low.is_some_and(|low| number < low) || setting.high.is_some_and(|high| number > high))
            {
                let what = format!("{}: the default of {} lies outside its limits", operation.key, setting.key);
                return Err(Error::argument(what));
            }
        }
        self.all.insert(operation.key.clone(), operation);
        Ok(())
    }

    /// The kind of step with this key.
    pub fn find(&self, key: &str) -> Result<&Operation> {
        self.all.get(key).ok_or_else(|| Error::name(format!("this program has no step {key}")))
    }

    /// All of them, in the order of their keys.
    pub fn operations(&self) -> impl Iterator<Item = &Operation> {
        self.all.values()
    }
}
