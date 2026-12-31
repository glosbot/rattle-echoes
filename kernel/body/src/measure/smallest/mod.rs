// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smallest box in any direction, the smallest ball and the smallest cylinder around bodies, and the box along any
//! three axes. All of them hold the exact bodies, not only their facets.

mod ball;
mod cloud;
mod cylinder;
mod flat;
mod hull;
mod support;
mod top;
mod turned_box;

pub use ball::Ball;
pub use cloud::Proof;
pub use cylinder::{Cylinder, LeastRound};
pub use support::{Extreme, Reach};
pub use turned_box::{Least, TurnedBox};

use super::Bounds;
use crate::{Body, Shapes};
use geom::Frame;
use num::Result;

/// The exact box of one or several bodies along the axes of a frame, in coordinates of the frame: `Reach::box_along`.
/// For many frames of the same bodies, prepare a `Reach` once.
pub fn box_along(shapes: &Shapes, bodies: &[&Body], frame: &Frame) -> Result<Bounds> {
    Reach::new(shapes, bodies)?.box_along(frame)
}

/// The box with the least volume or area around the bodies, turned any way: `Reach::smallest_box`.
pub fn smallest_box(shapes: &Shapes, bodies: &[&Body], least: Least) -> Result<TurnedBox> {
    Reach::new(shapes, bodies)?.smallest_box(least)
}

/// The smallest ball around the bodies: `Reach::smallest_ball`.
pub fn smallest_ball(shapes: &Shapes, bodies: &[&Body]) -> Result<Ball> {
    Reach::new(shapes, bodies)?.smallest_ball()
}

/// The smallest cylinder around the bodies: `Reach::smallest_cylinder`.
pub fn smallest_cylinder(shapes: &Shapes, bodies: &[&Body], least: LeastRound) -> Result<Cylinder> {
    Reach::new(shapes, bodies)?.smallest_cylinder(least)
}
