// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flat areas: what curves enclose, join, cut, intersect, triangulate. Lengths are in millimetres.

mod arc;
mod border;
mod boxes;
mod corners;
mod detours;
mod enclosed;
mod finder;
mod flat;
mod groups;
mod hull;
mod join;
mod knots;
mod lines;
mod meet;
mod net;
mod outlines;
mod room;
#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod test;
mod together;
mod triangulate;

pub use corners::{OPEN, closed};
pub use enclosed::{Area, Border, enclosed};
pub use hull::{BRIDGE, hull, minkowski};
pub use join::{common, cut, join};
pub use knots::{check_area, check_lines};
pub use lines::area_of;
pub use together::together;
pub use triangulate::{Triangles, triangulate, triangulate_within};
