// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Thread.

mod bolted_joint;
mod screw_press;
mod tap_connection;
mod turnbuckle;
mod valve_body;

use crate::Example;
use crate::draw::{at, level, polygon, raise};
use echoes_kernel::{
    Body, Result, Shapes, Vec3,
    solid::{End, cone},
    thread::{Side, Thread},
};
use std::f64::consts::PI;

pub(super) const ABOUT: &str = "Cuts a screw thread by the name it has on a drawing into a pin or a hole, or makes a \
                                whole threaded rod: metric, inch, pipe and the forms of lead screws.";

pub(super) const EXAMPLES: &[Example] =
    &[bolted_joint::EXAMPLE, tap_connection::EXAMPLE, screw_press::EXAMPLE, turnbuckle::EXAMPLE, valve_body::EXAMPLE];

/// The mean of the square of the distance from the axis, over one pitch, of a thread with flat crest and root.
/// Times pi it is the area of every cut across it. For a nut it says what the thread leaves free.
fn mean_square(thread: &Thread) -> f64 {
    let (size, shape) = (&thread.size, &thread.shape);
    // A gap makes the bolt thinner and the room in the nut wider.
    let air = if thread.side == Side::Outside { -thread.air } else { thread.air };
    let (low, high) = (size.flanks[0], size.flanks[1]);
    let (crest, root) = (shape.major / 2.0 + air, shape.minor / 2.0 + air);
    // How wide the ridge is at a distance from the axis.
    let lean = low.tan() + high.tan();
    let wide = |r: f64| size.ridge + air / low.cos() + air / high.cos() - (r - shape.pitch / 2.0) * lean;
    // Simpson's rule is exact here: what is added up is a polynomial of degree two.
    let middle = (root + crest) / 2.0;
    let sum = (root * wide(root) + 4.0 * middle * wide(middle) + crest * wide(crest)) * (crest - root) / 3.0;
    root * root + sum / size.pitch
}

/// The volume of a rod that is all thread, this long.
fn rod_volume(thread: &Thread, length: f64) -> f64 {
    PI * mean_square(thread) * length
}

/// A six-sided bar around the z axis, from one height to another. `across` is the width between two flat sides.
fn hexagon(shapes: &mut Shapes, across: f64, from: f64, to: f64) -> Result<Body> {
    let corner = across / 3f64.sqrt();
    let corners: Vec<_> = (0..6)
        .map(|i| {
            let turn = f64::from(i) * PI / 3.0;
            at(corner * turn.cos(), corner * turn.sin())
        })
        .collect();
    raise(shapes, &level(from), &[polygon(&corners)?], to - from)
}

/// The same bar with its corners turned off at 30 degrees at one end or at both, as on a nut.
fn chamfered(shapes: &mut Shapes, body: &Body, across: f64, faces: &[(f64, f64)]) -> Result<Body> {
    let mut body = body.clone();
    // Each face by its height and the way out of it along z.
    for &(height, out) in faces {
        // Longer than any nut or head is high, so that the cone cuts nothing off at the other end.
        let deep = across * 2.0;
        let end =
            |back: f64| End { centre: Vec3::Z * (height - out * back), radius: across * 0.48 + back * 3f64.sqrt() };
        let tool = cone(shapes, end(-0.01 * out.abs()), end(deep))?;
        body = echoes_kernel::intersect(shapes, &body, &tool)?;
    }
    Ok(body)
}

/// What is left behind the plane y = 0: one looks into it from the front.
fn half(shapes: &mut Shapes, body: &Body) -> Result<Body> {
    let front = crate::draw::block(shapes, Vec3::new(-300.0, -300.0, -300.0), Vec3::new(300.0, 0.0, 400.0))?;
    echoes_kernel::cut(shapes, body, &[&front])
}
