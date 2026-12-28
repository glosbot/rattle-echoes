// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A thread that is only written down: the body keeps its smooth wall.

use super::cutting::{Finish, Thread, wall};
use super::profile::Profile;
use super::size::Side;
use crate::outline::SAME;
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// What a drawing or a machine needs to know about a thread that the body does not show.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// As it is written on a drawing: `M10x1.5-6g`, with `-LH` for a left-hand thread.
    pub text: String,
    /// The diameter of the smooth pin or hole, in millimetres.
    pub wall: f64,
    /// Where the grooves have their whole depth, as heights along the axis: without the run-outs.
    pub whole: [f64; 2],
    /// Circles as deep as the grooves, at both ends of `whole`. A drawing after ISO 6410 shows the thread by a thin line
    /// through them.
    pub ground: [Segment; 2],
}

/// Checks that the body has the pin or the hole for a thread and says what a drawing shows of it. The body stays as it is.
/// `class` is one of `Size::classes`, or empty. Refused: a wall on which the thread could not be made, because it is
/// thinner than the ground of the grooves, or the hole wider than that.
pub fn shown(shapes: &Shapes, body: &Body, thread: &Thread, class: &str) -> Result<Shown> {
    thread.check()?;
    let size = &thread.size;
    if !class.is_empty() {
        size.limits(thread.side, class)?;
    }
    let outside = thread.side == Side::Outside;
    let profile = Profile::new(size, thread.side, &thread.shape, thread.air, 0.0)?;
    let ground = |height: f64| profile.radii[usize::from(outside)] + profile.grows * height;
    let wall = wall(shapes, body, thread)?;
    let what = if outside { "pin" } else { "hole" };
    let wall = wall.ok_or_else(|| Error::refused(format!("{}: the body has no round {what} there", size.name)))?;
    for height in thread.ends {
        if (wall.at(height) - ground(height)) * if outside { 1.0 } else { -1.0 } <= SAME {
            let (has, deep) = (2.0 * wall.at(height), 2.0 * ground(height));
            let text = format!("{}: the {what} has {has} mm, and the grooves go to {deep} mm", size.name);
            return Err(Error::refused(text));
        }
    }
    let shorter = |end: usize| if let Finish::RunOut(length) = thread.finish[end] { length } else { 0.0 };
    let whole = [thread.ends[0] + shorter(0), thread.ends[1] - shorter(1)];
    let circle = |height: f64| {
        let frame = Frame { origin: thread.axis.point(Vec3::Z * height), ..thread.axis };
        Segment { curve: Curve::Circle { frame, radius: ground(height) }, start: 0.0, end: TAU }
    };
    let mut text = size.name.clone();
    if !class.is_empty() {
        text = format!("{text}-{class}");
    }
    if thread.left {
        text.push_str("-LH");
    }
    Ok(Shown { text, wall: 2.0 * wall.at(0.0), whole, ground: whole.map(circle) })
}
