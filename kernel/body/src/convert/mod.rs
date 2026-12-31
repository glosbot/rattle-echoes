// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The same shape with other surfaces and other faces. No point of the skin moves.
//!
//! All functions work on the exact faces of a body (`exact::Body`), as a STEP file gives them or as `exact` finds them on
//! triangles. None of them changes what it gets.
//!
//! | wanted | function |
//! | --- | --- |
//! | the exact faces of a body, and a body from them that keeps each one as it is | `exact`, `body` |
//! | faces divided by angle, by area, in rows, where they close, at kinks, at knots | `divided` |
//! | neighbours on one surface as one face again | `united` |
//! | all faces and edges as splines | `splines` |
//! | all faces and edges as Bezier patches and curves | `beziers` |
//! | planes, cylinders, cones, balls, rings, lines, circles and ellipses in the place of splines that are nothing else | `recognised` |

mod chart;
mod divide;
mod extent;
mod grid;
mod plan;
mod recognised;
mod splines;
mod split;
mod tables;
mod work;

pub use divide::{Divided, Division, divided};
pub use recognised::{Recognised, recognised};
pub use splines::{beziers, splines};
pub use tables::{body, exact, united};
