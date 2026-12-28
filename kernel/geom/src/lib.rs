// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves and surfaces. Lengths are in millimetres, angles in radians.

mod angle;
mod check;
mod cloth;
mod conic;
pub mod crossing;
mod curve;
pub mod curve_tools;
mod drawn;
mod ellipse;
mod extent;
mod facets;
mod frame;
mod helix;
mod lines;
mod mend;
mod moved;
mod parallel;
pub mod patches;
mod same;
mod spline;
mod surface;

pub use angle::angle_near;
pub use conic::{Conic, Hyperbola, Parabola, Whole};
pub use curve::{Curve, Segment, Spline};
pub use facets::{DISTANCE, Patch};
pub use frame::Frame;
pub use helix::Helix;
pub use parallel::Parallel;
pub use spline::{Ends, Finder, Follows, Pulls, Way};
pub use surface::{Derivatives, Foot, SplineSurface, Surface};
