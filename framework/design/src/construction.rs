// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Planes and axes that are made from other things. All in the coordinates of one component; a plane is a frame whose
//! x and y are the axes that a sketch on it gets, and z is its normal.
//!
//! Where a new plane has its origin and x axis is a choice, and each function says which one. It is not measured
//! whether Fusion chooses the same.

use feature::{Axis, turn};
use geom::{Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use sketch::upright;

/// Fusion takes points closer together than this for one: 1e-6 cm.
pub(crate) const SAME: f64 = 1e-5;
/// Directions closer together than this angle are parallel. Where two planes cross at this angle, an error of 1e-6 mm
/// in one of them moves the line by 1 mm.
const PARALLEL: f64 = 1e-6;

/// A parallel plane, `distance` in millimetres along the normal. Its origin moves along and its axes stay.
pub fn offset_plane(plane: &Frame, distance: f64) -> Result<Frame> {
    if !distance.is_finite() {
        return Err(Error::refused(format!("a plane cannot be moved by {distance} mm")));
    }
    Ok(Frame { origin: plane.origin + plane.z * distance, ..*plane })
}

/// The given plane turned around an axis by an angle in radians, right-handed, with its origin and axes. It then goes
/// through the axis: a plane beside it is moved there along its normal first. Refused when the axis is not parallel to
/// the plane.
///
/// Its axes are then [`upright`], as in the files of Fusion that are named there.
pub fn plane_at_angle(axis: &Axis, angle: f64, plane: &Frame) -> Result<Frame> {
    if axis.direction.dot(plane.z).abs() > PARALLEL {
        return Err(Error::refused("a plane at an angle needs a line that runs along the given plane"));
    }
    let up_to_axis = plane.z * plane.local(axis.origin).z;
    if !angle.is_finite() {
        return Err(Error::refused(format!("a plane cannot be turned by {angle} rad")));
    }
    let turned = turn(axis, angle)?;
    let place = Frame::new(turned.point(plane.origin + up_to_axis), turned.vector(plane.z), turned.vector(plane.x));
    place.map(upright).ok_or_else(|| Error::broken("a turned plane has lost its axes"))
}

/// The plane through three points. `a` is its origin, and x runs along the line to `b`, or against it where the axes
/// would not be [`upright`]. Refused when the points lie on one line.
pub fn plane_through(a: Vec3, b: Vec3, c: Vec3) -> Result<Frame> {
    let (x, towards_c) = (b - a, c - a);
    let normal = x.cross(towards_c);
    // The area over the longest side is the distance of the third point from the line through the other two.
    let longest = x.length().max(towards_c.length()).max((c - b).length());
    let on_a_line = normal.length() <= SAME * longest;
    Frame::new(a, normal, x)
        .filter(|_| !on_a_line)
        .map(upright)
        .ok_or_else(|| Error::refused("three points on one line do not make a plane"))
}

/// The plane across a path at a place on it, from 0 at its start to 1 at its end, measured in length. Its normal
/// points along the path; its x axis is that of `Frame::around`. Refused at a corner of the path.
pub fn plane_on_path(path: &[Segment], place: f64) -> Result<Frame> {
    let (Some(first), Some(last)) = (path.first(), path.last()) else {
        return Err(Error::refused("a path without curves has no plane across it"));
    };
    if path.windows(2).any(|pair| (pair[1].start_point() - pair[0].end_point()).length() > SAME) {
        return Err(Error::refused("the curves of the path do not follow each other end to start"));
    }
    if place == 0.0 {
        return plane_across(first, first.start);
    }
    if place == 1.0 {
        return plane_across(last, last.end);
    }
    if !(0.0 < place && place < 1.0) {
        return Err(Error::refused(format!("a place on a path lies between 0 and 1, not at {place}")));
    }
    let lengths: Vec<f64> = path.iter().map(Segment::length).collect();
    let mut run = place * lengths.iter().sum::<f64>();
    for (i, piece) in path.iter().enumerate() {
        if run < lengths[i] - SAME || i + 1 == path.len() {
            return plane_across(piece, parameter_after(piece, run, lengths[i]));
        }
        if run <= lengths[i] + SAME {
            let (before, after) = (plane_across(piece, piece.end)?, plane_across(&path[i + 1], path[i + 1].start)?);
            if (before.z - after.z).length() > PARALLEL {
                return Err(Error::refused("the path has a corner at this place, so no plane stands across it"));
            }
            return Ok(after);
        }
        run -= lengths[i];
    }
    Err(Error::broken("a place on a path lies on none of its curves"))
}

fn plane_across(piece: &Segment, t: f64) -> Result<Frame> {
    let forwards = if piece.start <= piece.end { 1.0 } else { -1.0 };
    let [point, speed, _] = piece.curve.derivatives(t);
    Frame::around(point, speed * forwards)
        .ok_or_else(|| Error::refused("the path has no direction at this place, so no plane stands across it"))
}

/// The parameter at which a piece has run so far from its start. `whole` is its length.
fn parameter_after(piece: &Segment, run: f64, whole: f64) -> f64 {
    let at = |part: f64| piece.start + (piece.end - piece.start) * part;
    let (mut low, mut high) = (0.0, 1.0);
    // Right at once on lines and circles. The others take a few of Newton's steps, or halves where those lead away.
    let mut part = run / whole;
    for _ in 0..60 {
        let miss = Segment { end: at(part), ..piece.clone() }.length() - run;
        if miss.abs() < 1e-10 * whole {
            break;
        }
        if miss > 0.0 {
            high = part
        } else {
            low = part
        }
        let speed = piece.curve.derivatives(at(part))[1].length() * (piece.end - piece.start).abs();
        let next = part - miss / speed;
        part = if low < next && next < high { next } else { (low + high) / 2.0 };
    }
    at(part)
}

/// The line where two planes cross. Refused when they are parallel.
///
/// It runs along the first normal × the second. Which way it runs in Fusion is not measured; that only matters for a
/// turn that is no full circle.
pub fn axis_of_planes(a: &Frame, b: &Frame) -> Result<Axis> {
    let across = a.z.cross(b.z);
    let direction = across.unit().filter(|_| across.length() > PARALLEL);
    let direction = direction.ok_or_else(|| Error::refused("two parallel planes have no common line"))?;
    let towards_b = direction.cross(a.z);
    let origin = a.origin - towards_b * (b.local(a.origin).z / towards_b.dot(b.z));
    Ok(Axis { origin, direction })
}

/// The line through a point that stands at a right angle on a face. The point may lie beside a flat face, but not
/// beside a curved one.
pub fn axis_across(face: &Surface, point: Vec3) -> Result<Axis> {
    let foot = face.nearest(point);
    if !matches!(face, Surface::Plane { .. }) && foot.distance.abs() > SAME {
        return Err(Error::refused("the point does not lie on the curved face"));
    }
    let direction = face.normal(foot.u, foot.v);
    let direction = direction.ok_or_else(|| Error::refused("the face has no normal at this point"))?;
    Ok(Axis { origin: point, direction })
}
