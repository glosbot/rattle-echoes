// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Spline curves and surfaces with weights.

mod along;
pub(crate) mod basis;
mod beside;
pub(crate) mod curve;
mod fitted;
mod grid;
mod longer;
pub(crate) mod make;
pub(crate) mod net;
mod place;
mod pulls;
pub(crate) mod search;
pub(crate) mod surface;

pub use grid::{Ends, Way};
pub use pulls::{Follows, Pulls};
pub use surface::Finder;

#[cfg(test)]
mod fitted_tests;
#[cfg(test)]
pub(crate) mod tests;
