// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The program that lists, describes and builds the designs. How it is used: README.md.

mod command;
mod describe;
mod drawer;
mod fonts;
mod list;
mod make;

pub use command::{Ended, start};
pub use drawer::Drawer;
pub use list::{DESIGNS, Design};
