// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Designs that show what each operation does. Every operation has at least three of them, each a whole part or a
//! small assembly with settings to play with. People and AI agents read them to learn the kernel.

pub mod draw;
mod example;
mod list;
mod setting;
mod stage;

mod booleans;
mod curves;
mod document;
mod edges;
mod faces;
mod files;
mod flat_areas;
mod free_forms;
mod measuring;
mod meshes;
mod patterns;
mod sheet_metal;
mod sketch_changes;
mod sketch_curves;
mod sketch_rules;
mod solids;
mod surfaces;
mod views;

pub use example::{Example, Group, Operation};
pub use list::{examples, find, groups};
pub use setting::{Kind, Setting, Values};
pub use stage::{Look, Note, Part, Role, Stage, Step};
