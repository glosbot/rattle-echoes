// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Tools for every curve. They work on a `Segment`, a piece of any curve, or on a spline.
//!
//! What only fits a curve within a limit says how the limit is kept: `simple` bounds the distance over the whole curve
//! with the hull of the control points, the others look at many places between two knots.

mod bend;
mod change;
mod equations;
mod extend;
mod fit;
mod follow;
mod join;
mod length;
mod make;
mod near;
mod offset;
mod simple;
mod special;
mod spots;
mod through;

pub use bend::{CurveBend, SurfaceBend};
pub use extend::Extend;
pub use fit::Fit;
pub use near::{Near, Shape, Spot, near};
pub use special::{Special, SpecialPlace};

pub(crate) use bend::rising;
pub(crate) use equations::exact;
pub(crate) use follow::follow;
pub(crate) use length::integral;
