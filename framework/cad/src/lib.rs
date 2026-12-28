// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The layer that designs are written with: typed calls that draw and build, parameters from which a panel comes, and
//! helpers for sketches and parts. How a design is written: README.md.

pub mod calls;
pub mod json;
mod model;
pub mod outside;
pub mod parameters;
pub mod place;
pub mod python;
pub mod schema;
pub mod settings;
pub mod shared;
pub mod stop;

pub use calls::*;
pub use model::Model;
pub use outside::Outside;
pub use place::Place;
pub use schema::Schema;
pub use settings::{Setting, Settings};
pub use stop::{Result, Stop, attempt};
