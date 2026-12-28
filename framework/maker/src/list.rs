// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Which designs the program has.

use cad::Model;

/// A design with the files that its crate keeps for it.
#[derive(Clone, Copy, Debug)]
pub struct Design {
    /// Its name, its settings and its build function.
    pub model: &'static Model,
    /// The path under which the design reads each file, and the content.
    pub files: &'static [(&'static str, &'static str)],
}

/// All designs, in the order in which they are listed.
pub const DESIGNS: &[Design] = &[
    Design { model: &hello_box::HELLO_BOX, files: &[] },
    Design { model: &te_sign_v3::TE_SIGN_V3, files: &[te_sign_v3::PLAN] },
    Design { model: &icefinder_v0::ICEFINDER_V0, files: icefinder_v0::FILES },
];
