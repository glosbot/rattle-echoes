// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The values of an example that a user can change.

use echoes_kernel::{Error, Result};

/// One value with its limits. Every value between them has to give a sound design.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    /// The name by which the example asks for it: small letters, digits and `_`.
    pub key: &'static str,
    /// What the user reads: "Depth of the counterbore".
    pub name: &'static str,
    /// What it takes, and what it is at the start.
    pub kind: Kind,
}

/// What a setting takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Any number between two limits. The unit is "mm", "deg", "" for a share or a factor, and so on.
    Number {
        /// At the start.
        default: f64,
        /// The lowest one.
        low: f64,
        /// The highest one.
        high: f64,
        /// How far one move of the slider goes.
        step: f64,
        /// For the user, nothing is converted.
        unit: &'static str,
    },
    /// A whole number between two limits.
    Count {
        /// At the start.
        default: u32,
        /// The lowest one.
        low: u32,
        /// The highest one.
        high: u32,
    },
    /// On or off.
    Switch {
        /// At the start.
        default: bool,
    },
    /// One of some words. The first one counts at the start.
    Choice {
        /// What there is to choose, in words for the user.
        options: &'static [&'static str],
    },
}

impl Setting {
    /// A length in millimetres that moves in steps of 0.5.
    pub const fn length(key: &'static str, name: &'static str, default: f64, low: f64, high: f64) -> Setting {
        Setting { key, name, kind: Kind::Number { default, low, high, step: 0.5, unit: "mm" } }
    }

    /// An angle in degrees that moves in steps of 1. The example turns it into radians.
    pub const fn angle(key: &'static str, name: &'static str, default: f64, low: f64, high: f64) -> Setting {
        Setting { key, name, kind: Kind::Number { default, low, high, step: 1.0, unit: "deg" } }
    }

    /// A share or a factor that moves in steps of 0.05.
    pub const fn factor(key: &'static str, name: &'static str, default: f64, low: f64, high: f64) -> Setting {
        Setting { key, name, kind: Kind::Number { default, low, high, step: 0.05, unit: "" } }
    }

    /// How many there are of something.
    pub const fn count(key: &'static str, name: &'static str, default: u32, low: u32, high: u32) -> Setting {
        Setting { key, name, kind: Kind::Count { default, low, high } }
    }

    /// On or off.
    pub const fn switch(key: &'static str, name: &'static str, default: bool) -> Setting {
        Setting { key, name, kind: Kind::Switch { default } }
    }

    /// One of some words.
    pub const fn choice(key: &'static str, name: &'static str, options: &'static [&'static str]) -> Setting {
        Setting { key, name, kind: Kind::Choice { options } }
    }

    /// Its values worth a trial besides the one at the start: both ends, the other position, the other words.
    pub fn trials(&self) -> Vec<f64> {
        match self.kind {
            Kind::Number { default, low, high, .. } => [low, high].into_iter().filter(|x| *x != default).collect(),
            Kind::Count { default, low, high } => {
                [low, high].into_iter().filter(|x| *x != default).map(f64::from).collect()
            }
            Kind::Switch { default } => vec![f64::from(u8::from(!default))],
            Kind::Choice { options } => (1..options.len()).map(|number| number as f64).collect(),
        }
    }

    fn at_start(&self) -> f64 {
        match self.kind {
            Kind::Number { default, .. } => default,
            Kind::Count { default, .. } => f64::from(default),
            Kind::Switch { default } => f64::from(u8::from(default)),
            Kind::Choice { .. } => 0.0,
        }
    }

    fn takes(&self, value: f64) -> bool {
        match self.kind {
            Kind::Number { low, high, .. } => (low..=high).contains(&value),
            Kind::Count { low, high, .. } => {
                value.fract() == 0.0 && (f64::from(low)..=f64::from(high)).contains(&value)
            }
            Kind::Switch { .. } => value == 0.0 || value == 1.0,
            Kind::Choice { options } => value.fract() == 0.0 && value >= 0.0 && value < options.len() as f64,
        }
    }
}

/// The values of all settings of an example: a switch counts as 0 or 1, a choice as the number of its word from 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    settings: &'static [Setting],
    values: Vec<f64>,
}

impl Values {
    /// Those at the start.
    pub fn new(settings: &'static [Setting]) -> Values {
        Values { settings, values: settings.iter().map(Setting::at_start).collect() }
    }

    /// Changes one of them. Refused for a key that is not there and for a value beyond its limits.
    pub fn set(&mut self, key: &str, value: f64) -> Result<()> {
        let place = self.place(key)?;
        if !self.settings[place].takes(value) {
            return Err(Error::refused(format!("{} does not take {value}", self.settings[place].name)));
        }
        self.values[place] = value;
        Ok(())
    }

    /// The value of any setting as a number.
    pub fn number(&self, key: &str) -> Result<f64> {
        Ok(self.values[self.place(key)?])
    }

    /// An angle that is set in degrees, in radians.
    pub fn angle(&self, key: &str) -> Result<f64> {
        self.number(key).map(f64::to_radians)
    }

    /// How many.
    pub fn count(&self, key: &str) -> Result<u32> {
        self.number(key).map(|value| value as u32)
    }

    /// Whether a switch is on.
    pub fn is_on(&self, key: &str) -> Result<bool> {
        self.number(key).map(|value| value != 0.0)
    }

    /// The word that is chosen.
    pub fn choice(&self, key: &str) -> Result<&'static str> {
        let place = self.place(key)?;
        let chosen = match self.settings[place].kind {
            Kind::Choice { options } => options.get(self.values[place] as usize).copied(),
            _ => None,
        };
        chosen.ok_or_else(|| Error::argument(format!("{key} is not a choice")))
    }

    fn place(&self, key: &str) -> Result<usize> {
        let place = self.settings.iter().position(|setting| setting.key == key);
        place.ok_or_else(|| Error::argument(format!("there is no setting {key}")))
    }
}
