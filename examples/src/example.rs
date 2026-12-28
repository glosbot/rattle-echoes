// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What an example is, and where it stands in the catalog.

use crate::{Setting, Stage, Values};
use echoes_kernel::Result;

/// One design. Its file is `src/GROUP/OPERATION/KEY.rs`, with the folders of its group and its operation.
#[derive(Clone, Copy, Debug)]
pub struct Example {
    /// The name of its file: small letters, digits and `_`.
    pub key: &'static str,
    /// What the part is, as a person would call it: "Hydraulic manifold".
    pub name: &'static str,
    /// Two to four sentences: what the part is for, and what the operation does in it.
    pub about: &'static str,
    /// What to look at in the 3D view, and what to change to see it better.
    pub look_at: &'static str,
    /// The variants of the operation that it shows, word for word as in `Operation::built`.
    pub variants: &'static [&'static str],
    /// Two to five values that change what the operation does.
    pub settings: &'static [Setting],
    /// Makes it.
    pub build: fn(&mut Stage, &Values) -> Result<()>,
}

/// An operation of the kernel with its examples.
#[derive(Clone, Copy, Debug)]
pub struct Operation {
    /// Its id in the list of operations.
    pub id: &'static str,
    /// The name of its folder and module.
    pub folder: &'static str,
    /// Its name for people.
    pub name: &'static str,
    /// What it does, in one or two plain sentences. Empty while it has no examples.
    pub about: &'static str,
    /// The variants that the kernel can do.
    pub built: &'static [&'static str],
    /// The variants that nobody has written yet. An operation without any that is built has no examples.
    pub missing: &'static [&'static str],
    /// At least three when anything is built.
    pub examples: &'static [Example],
}

/// Operations that belong together.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    /// The name of its folder and module.
    pub folder: &'static str,
    /// Its name for people.
    pub name: &'static str,
    /// In the order of the list of operations.
    pub operations: &'static [Operation],
}

impl Example {
    /// The stage with everything that it makes with these values.
    pub fn make(&self, values: &Values) -> Result<Stage> {
        let mut stage = Stage::default();
        (self.build)(&mut stage, values)?;
        Ok(stage)
    }
}

impl Operation {
    /// The id of an example of this operation: `hole_manifold`.
    pub fn id_of(&self, example: &Example) -> String {
        format!("{}_{}", self.id, example.key)
    }
}

impl Group {
    /// Where the source of an example lies, from the folder of this crate.
    pub fn file_of(&self, operation: &Operation, example: &Example) -> String {
        format!("src/{}/{}/{}.rs", self.folder, operation.folder, example.key)
    }
}
