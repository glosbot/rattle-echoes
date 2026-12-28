// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces through curves, points and borders, and work on surfaces that are there. They are functions that give surfaces,
//! no bodies.
//!
//! | wanted | function |
//! | --- | --- |
//! | between two curves, or from a curve to a point | `ruled`, `ruled_to_point` |
//! | in a border of two, three or four curves and nothing else | `coons`, `moved_along` |
//! | between four curves, smooth to its neighbours, borders exact | `four_sided` |
//! | in any border, smooth to its neighbours, through curves and points inside | `filled` |
//! | through a net of curves | `through_net` |
//! | near points without an order | `near_points` |
//! | from a net of points | `bezier`, `joined`, `bezier_pieces` |
//! | a round or flat surface as a spline | `as_spline` |
//! | longer, or at a distance | `extended`, `offset` |
//! | how it bends at a place | `bend` |
//!
//! To divide a spline surface, cut a range out of it, raise its degrees, add knots, turn it around or let u and v change
//! places are functions of `SplineSurface` itself.

mod base;
mod bend;
mod bezier;
mod cloud;
mod convert;
mod coons;
mod extend;
mod fill;
mod mixed;
mod net;
mod offset;
mod plate;
mod refit;
mod ruled;
mod side;

pub use bend::{Bend, bend};
pub use bezier::{bezier, bezier_pieces, joined};
pub use cloud::near_points;
pub use convert::as_spline;
pub use coons::{Blend, TOUCH, coons, moved_along, whole};
pub use extend::{Border, Going, extended};
pub use fill::{Filled, Inside, filled, four_sided};
pub use net::{Laid, through_net};
pub use offset::{Offset, offset};
pub use ruled::{Pairing, facing, ruled, ruled_to_point};
pub use side::{Limits, Neighbour, Side, Smooth};
