// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A design that can be built.

use crate::calls::Component;
use crate::{Outside, Result, Schema, Settings};
use std::fmt;

/// One design that can be built.
pub struct Model {
    /// Its name in a program, in small letters: `test_box`.
    pub id: &'static str,
    /// What can be chosen. Some designs have nothing.
    pub schema: Option<fn() -> Schema>,
    /// Builds it in the root component of an open document. The settings are complete.
    pub build: fn(&Component, &Settings, &dyn Outside) -> Result<()>,
}

impl fmt::Debug for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Model({})", self.id)
    }
}

impl Model {
    /// Builds the design with these settings and the defaults of its schema for all others.
    pub fn run(&self, root: &Component, settings: &Settings, outside: &dyn Outside) -> Result<()> {
        match self.schema {
            Some(schema) => (self.build)(root, &settings.complete(&schema())?, outside),
            None => (self.build)(root, settings, outside),
        }
    }
}
