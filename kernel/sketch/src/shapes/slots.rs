// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Slots: what a round cutter leaves on a straight way or along an arc. Each is drawn as four curves in walking order,
//! counter-clockwise: the side to the right of the way, the round end, the other side, the round beginning.

use super::{add, left, level, long, on_circle, rounds};
use crate::plane::TOUCH;
use crate::{CurveKind, Drawing};
use num::{Error, Result, Vec3};
use std::f64::consts::{PI, TAU};

/// Draws a straight slot between the centres of its round ends.
pub fn slot(drawing: &mut Drawing, from: Vec3, to: Vec3, width: f64) -> Result<[u32; 4]> {
    level(&[from, to])?;
    let radius = long(width, "a slot has a width")? / 2.0;
    let way = to - from;
    let side = left(way) / long(way.length(), "a slot has a length between its centres")? * radius;
    let places = [from - side, to - side, to + side, from + side].map(|place| drawing.point(place));
    let centres = [from, to].map(|place| drawing.point(place));
    let kinds = [
        CurveKind::Line { start: places[0], end: places[1] },
        CurveKind::Arc { centre: centres[1], start: places[1], end: places[2] },
        CurveKind::Line { start: places[2], end: places[3] },
        CurveKind::Arc { centre: centres[0], start: places[3], end: places[0] },
    ];
    Ok(kinds.map(|kind| add(drawing, kind)))
}

/// Draws a straight slot from its farthest points, over the round ends. Refused when it is not longer than wide.
pub fn slot_overall(drawing: &mut Drawing, from: Vec3, to: Vec3, width: f64) -> Result<[u32; 4]> {
    level(&[from, to])?;
    let way = to - from;
    let length = long(way.length(), "a slot has a length")?;
    if length - width <= TOUCH {
        return Err(Error::refused(format!("a slot of {length} mm has to be longer than its width of {width} mm")));
    }
    let in_by = way / length * (width / 2.0);
    slot(drawing, from + in_by, to - in_by, width)
}

/// Draws a straight slot from its middle and the centre of one round end.
pub fn slot_about(drawing: &mut Drawing, middle: Vec3, to: Vec3, width: f64) -> Result<[u32; 4]> {
    slot(drawing, middle * 2.0 - to, to, width)
}

/// Draws a slot along the arc through three places: the centre of one round end, a place of the middle line, and the
/// centre of the other end.
pub fn slot_along(drawing: &mut Drawing, from: Vec3, by: Vec3, to: Vec3, width: f64) -> Result<[u32; 4]> {
    let (centre, _, sweep) = rounds::through(from, by, to)?;
    let from = if sweep > 0.0 { from } else { to };
    bent(drawing, centre, from, sweep.abs(), width)
}

/// Draws a slot along an arc: its centre, the centre of the round end where it begins, and the angle over which it goes on
/// from there, clockwise when below 0.
pub fn slot_bent(drawing: &mut Drawing, centre: Vec3, from: Vec3, sweep: f64, width: f64) -> Result<[u32; 4]> {
    level(&[centre, from])?;
    let begins = (from - centre).y.atan2((from - centre).x);
    let from = if sweep < 0.0 { on_circle(centre, (from - centre).length(), begins + sweep) } else { from };
    bent(drawing, centre, from, sweep.abs(), width)
}

fn bent(drawing: &mut Drawing, centre: Vec3, from: Vec3, sweep: f64, width: f64) -> Result<[u32; 4]> {
    let half = long(width, "a slot has a width")? / 2.0;
    let out = from - centre;
    let radius = long(out.length(), "the arc of a slot has a radius")?;
    if radius - half <= TOUCH {
        return Err(Error::refused(format!(
            "a slot {width} mm wide has no inner side on an arc with a radius of {radius} mm"
        )));
    }
    if !(sweep * radius > TOUCH && sweep < TAU) {
        return Err(Error::refused(format!("a slot cannot go over an angle of {sweep}")));
    }
    if sweep > PI && 2.0 * radius * (sweep / 2.0).sin() - width <= TOUCH {
        return Err(Error::refused("the round ends of a slot along an arc run into each other"));
    }
    let first = out.y.atan2(out.x);
    let last = first + sweep;
    let place = |far: f64, angle: f64| on_circle(centre, far, angle);
    let (inner, outer) = (radius - half, radius + half);
    let places = [place(outer, first), place(outer, last), place(inner, last), place(inner, first)];
    let places = places.map(|place| drawing.point(place));
    let centres = [centre, from, place(radius, last)].map(|place| drawing.point(place));
    let kinds = [
        CurveKind::Arc { centre: centres[0], start: places[0], end: places[1] },
        CurveKind::Arc { centre: centres[2], start: places[1], end: places[2] },
        CurveKind::Arc { centre: centres[0], start: places[3], end: places[2] },
        CurveKind::Arc { centre: centres[1], start: places[3], end: places[0] },
    ];
    Ok(kinds.map(|kind| add(drawing, kind)))
}
