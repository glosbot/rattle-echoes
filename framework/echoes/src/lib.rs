// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Whole designs in one crate: what they are written with, and `make`, which builds one and gives its files. README.md has
//! an example.
//!
//! What stands here is what a design outside of this repository may build on. The crates behind it are its inside: they
//! may change from one version to the next without a word.

mod made;

pub use cad::*;
pub use design::Report;
pub use echoes_kernel as kernel;
pub use fusion::Written;
pub use io::json::Json;
pub use made::{Made, make, make_with};
