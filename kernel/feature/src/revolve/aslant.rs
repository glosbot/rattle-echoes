// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines in a plane that does not hold the axis.

use super::profile::profile;
use crate::outline::SAME;
use crate::{Axis, Revolve, Sweep, revolve, sweep, turn};
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// The axis as a line in the plane of a sketch: where it lies, seen square to the sketch. `revolve` takes it. An axis
/// square to the sketch is refused.
pub fn projected_axis(place: &Frame, axis: &Axis) -> Result<Axis> {
    let onto = |v: Vec3| v - place.z * v.dot(place.z);
    let along = axis.direction.unit().and_then(|d| onto(d).unit().filter(|_| onto(d).length() > 1e-9));
    let direction = along.ok_or_else(|| Error::refused("the axis stands square to the plane of the outline"))?;
    Ok(Axis { origin: place.origin + onto(axis.origin - place.origin), direction })
}

/// `revolve` around an axis that lies beside or aslant to the plane of the outline. The outline may not cross the line
/// over which the axis stands, `projected_axis`, because the body would run through itself there. An axis in the plane
/// gives what `revolve` gives.
pub fn revolve_aslant(shapes: &mut Shapes, step: &Revolve) -> Result<Body> {
    let across = projected_axis(&step.place, &step.axis)?;
    let same = step.axis.direction.unit().is_some_and(|d| d.cross(across.direction).length() < 1e-9);
    if same && (across.origin - step.axis.origin).cross(across.direction).length() < SAME {
        return revolve(shapes, step);
    }
    let (low, high) = (step.start.min(step.end), step.start.max(step.end));
    if !(high > low && high - low < TAU + 1e-9) {
        return Err(Error::refused(format!("nothing can be revolved from {} to {} radians", step.start, step.end)));
    }
    profile(&step.place, step.borders, &across, step.solid)?;
    let own = step.borders.iter().flatten().next();
    let (_, piece) = own.ok_or_else(|| Error::refused("a revolution needs an outline"))?;
    let place = turned_by(&step.place, &step.axis, low)?;
    let start = place.point(piece.curve.point((piece.start + piece.end) / 2.0));
    let up = step.axis.direction.unit().ok_or_else(|| Error::argument("a revolution needs an axis"))?;
    let centre = step.axis.origin + up * (start - step.axis.origin).dot(up);
    let frame = Frame::new(centre, up, start - centre);
    let frame = frame.ok_or_else(|| Error::refused("the outline touches the axis"))?;
    let radius = (start - centre).length();
    let path = [Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: high - low }];
    sweep(
        shapes,
        &Sweep {
            place,
            borders: step.borders,
            path: &path,
            keeps_direction: false,
            twist: 0.0,
            scale: 1.0,
            solid: step.solid,
        },
    )
}

fn turned_by(place: &Frame, axis: &Axis, angle: f64) -> Result<Frame> {
    let matrix = turn(axis, angle)?;
    Ok(Frame {
        origin: matrix.point(place.origin),
        x: matrix.vector(place.x),
        y: matrix.vector(place.y),
        z: matrix.vector(place.z),
    })
}
