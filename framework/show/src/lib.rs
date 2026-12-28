// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pictures of what an operation makes, with its size beside them: one PNG for each variant, and a list of all of them.
//! Each group of operations has a program in `examples` that builds one body for each of its variants.

mod drawing;
mod folder;

pub use drawing::{Painted, drawing, sight};
pub use folder::Show;
