// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What parts are made of and how they look: a library of materials and looks, the user's own entries and stock, which
//! look counts on a part, and what the parts weigh. A value that nobody can prove stays unknown, and so does everything that
//! would be worked out from it.

mod assign;
mod assigned;
mod change;
mod entry;
mod error;
mod fields;
mod layout;
mod library;
mod look;
mod mass;
mod material;
mod old;
mod scene_look;
mod scene_material;
mod shelf;
mod stated;
mod stock;
mod store;
mod surface;

pub use assign::{Assignment, On, Spot};
pub use assigned::{Assigned, Body, By, Chosen, NONE, Occurrence, Origin, Parts, Shown};
pub use entry::{Entry, Head, Sourced, Status};
pub use error::{Error, Why};
pub use library::{FORMAT, Imported, Library};
pub use look::{Absorption, Colour, Emission, Look, Textures};
pub use mass::{Total, Weighed, mass, write_mass};
pub use material::{Material, Property, Quantity};
pub use scene_look::SceneLook;
pub use scene_material::SceneMaterial;
pub use shelf::Shelf;
pub use stated::Stated;
pub use store::{Answer, List, Store};
pub use surface::{Direction, Layers, Pattern, PatternKind};
