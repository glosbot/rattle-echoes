// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lattices: bodies from a function in space. [`mesh`] makes a closed mesh of all points where a function is below 0;
//! [`skin`] and [`bars`] are such functions, and [`fill`] puts one into a body.
//!
//! Lengths in millimetres, angles in radians.

mod bars;
mod combine;
mod fill;
mod inside;
mod lattice;
mod net;
mod skin;
mod struts;

pub use bars::{Bar, bars, bars_everywhere};
pub use combine::{common, cut, join, join_round};
pub use fill::{fill, fill_body};
pub use inside::inside;
pub use lattice::Lattice;
pub use net::mesh;
pub use skin::{Skin, Wall, skin, skin_by};
pub use struts::{Struts, repeat, struts};
