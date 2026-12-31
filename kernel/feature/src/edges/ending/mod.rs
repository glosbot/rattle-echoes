// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ends of bevels and roundings that a single flat face does not cut off: round walls, corners of four and more faces,
//! and edges that go on without a bevel or a rounding of their own.
//!
//! The tool along the edge goes on beyond its end, and what lies behind the faces across is taken off it again. These
//! faces are thought to go on beyond their borders. So the end of the new face lies on their exact surfaces, and the
//! same rule serves outer edges and inner ones, bevels and roundings. It is chosen; the judges make the same bodies.
//!
//! Each half of the edge gets a tool of its own, so that one end has nothing to do with the other.

mod behind;
mod flat;
mod walls;

pub(super) use flat::{across, ends_flat, steps};
pub(super) use walls::{Walls, places, stop};
