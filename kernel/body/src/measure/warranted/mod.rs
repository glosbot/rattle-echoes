// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Volume, area, length, centre and moments of inertia with a largest error for each number.
//!
//! - `number`: a number with its error, and what follows from masses: other places, sums, main axes, radii of gyration.
//! - `cheb`, `bezier`, `chart`: polynomials, parts of splines and surfaces, each with bounds beside the real line.
//! - `trail`: the borders of a face as parameters of its surface, and how close they are to the edges.
//! - `cell`: integrals over a region of parameters.
//! - `faces`, `wire`: whole bodies, and curves.

mod bezier;
mod cell;
mod chart;
mod cheb;
mod faces;
mod normal;
mod number;
mod trail;
mod wire;

pub use faces::{Warranted, warranted, warranted_faces};
pub use number::{MainAxis, Mass, Sure};
pub use wire::warranted_curves;
