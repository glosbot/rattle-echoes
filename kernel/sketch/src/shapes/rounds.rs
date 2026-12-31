// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Circles, arcs, ellipses and conics.

use super::{add, left, level, long, on_circle};
use crate::drawing::THIN;
use crate::edit::ends_of;
use crate::plane::{TOUCH, given};
use crate::{CurveKind, Drawing};
use geom::{Segment, Spline};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Three places whose triangle is flatter than this, as the sine of its largest angle, lie on a line.
const STRAIGHT: f64 = 1e-9;

/// Draws a circle.
pub fn circle(drawing: &mut Drawing, centre: Vec3, radius: f64) -> Result<u32> {
    level(&[centre])?;
    long(radius, "a circle has a radius")?;
    let centre = drawing.point(centre);
    Ok(add(drawing, CurveKind::Circle { centre, radius }))
}

/// Draws the circle of which two places are the ends of a diameter.
pub fn circle_across(drawing: &mut Drawing, one: Vec3, other: Vec3) -> Result<u32> {
    level(&[one, other])?;
    circle(drawing, (one + other) / 2.0, (other - one).length() / 2.0)
}

/// Draws the circle through three places. Refused when they lie on a line.
pub fn circle_through(drawing: &mut Drawing, places: [Vec3; 3]) -> Result<u32> {
    let (centre, radius, _) = through(places[0], places[1], places[2])?;
    circle(drawing, centre, radius)
}

/// Draws the arc from one place through another to a third.
pub fn arc(drawing: &mut Drawing, start: Vec3, by: Vec3, end: Vec3) -> Result<u32> {
    let (centre, _, sweep) = through(start, by, end)?;
    let (start, end) = if sweep > 0.0 { (start, end) } else { (end, start) };
    let [centre, start, end] = [centre, start, end].map(|place| drawing.point(place));
    Ok(add(drawing, CurveKind::Arc { centre, start, end }))
}

/// Centre, radius and angle of the arc from `a` through `b` to `c`; the angle is below 0 when it runs clockwise.
pub(super) fn through(a: Vec3, b: Vec3, c: Vec3) -> Result<(Vec3, f64, f64)> {
    level(&[a, b, c])?;
    let (u, v) = (b - a, c - a);
    let cross = u.cross(v).z;
    let sides = [u.length(), v.length(), (c - b).length()];
    for side in sides {
        long(side, "two of three places on a circle have a distance")?;
    }
    let longest = sides.into_iter().fold(0.0, f64::max);
    if cross.abs() <= STRAIGHT * longest * longest {
        return Err(Error::refused("three places on a line have no circle"));
    }
    let to_centre = left(v * u.dot(u) - u * v.dot(v)) / (-2.0 * cross);
    let centre = a + Vec3 { z: 0.0, ..to_centre };
    let angle = |p: Vec3| (p - centre).y.atan2((p - centre).x);
    let turn = (angle(c) - angle(a)).rem_euclid(TAU);
    Ok((centre, to_centre.length(), if cross > 0.0 { turn } else { turn - TAU }))
}

/// Draws the arc around a centre, counter-clockwise from a place to the direction of another one. The first gives the
/// radius. When both lie in one direction it is the whole circle.
pub fn arc_by_centre(drawing: &mut Drawing, centre: Vec3, start: Vec3, end: Vec3) -> Result<u32> {
    level(&[centre, start, end])?;
    let radius = long((start - centre).length(), "an arc has a radius")?;
    let way = Vec3 { z: 0.0, ..end - centre };
    let way = way.unit().ok_or_else(|| Error::refused("an arc ends in its centre"))?;
    let end = Vec3 { z: start.z, ..centre + way * radius };
    let [centre, start, end] = [centre, start, end].map(|place| drawing.point(place));
    Ok(add(drawing, CurveKind::Arc { centre, start, end }))
}

/// Draws the arc that begins in a place and turns around a centre by an angle, clockwise when below 0. A whole turn or
/// more is refused: that is a circle.
pub fn arc_swept(drawing: &mut Drawing, centre: Vec3, start: Vec3, sweep: f64) -> Result<u32> {
    level(&[centre, start])?;
    let out = start - centre;
    let radius = long(out.length(), "an arc has a radius")?;
    if !(sweep.abs() < TAU && sweep.abs() * radius > TOUCH) {
        return Err(Error::refused(format!("an arc cannot turn by an angle of {sweep}")));
    }
    let end = on_circle(centre, radius, out.y.atan2(out.x) + sweep);
    let (start, end) = if sweep > 0.0 { (start, end) } else { (end, start) };
    let [centre, start, end] = [centre, start, end].map(|place| drawing.point(place));
    Ok(add(drawing, CurveKind::Arc { centre, start, end }))
}

/// Draws the arc that goes on from the end of a curve without a corner and ends in a place. It begins at the end of the
/// curve that is nearer to `near`, and shares its point there.
///
/// Refused: a place straight ahead or straight behind, where no arc leads, and a curve without ends.
pub fn arc_onwards(drawing: &mut Drawing, curve: u32, near: Vec3, to: Vec3) -> Result<u32> {
    given(near)?;
    let end = ends_of(drawing, curve)?.near(near);
    level(&[end.place, to])?;
    let chord = to - end.place;
    let long_way = long(chord.length(), "an arc has a chord")?;
    let normal = left(end.outwards);
    let side = chord.dot(normal);
    if side.abs() <= STRAIGHT * long_way {
        return Err(Error::refused("no arc goes on from the curve to a place on its tangent"));
    }
    let centre = end.place + normal * (chord.dot(chord) / (2.0 * side));
    let (centre, last) = (drawing.point(centre), drawing.point(Vec3 { z: end.place.z, ..to }));
    let (start, end) = if side > 0.0 { (end.point, last) } else { (last, end.point) };
    Ok(add(drawing, CurveKind::Arc { centre, start, end }))
}

/// Draws an ellipse. `major` leads from the centre to the end of one axis, `minor` is half the length of the other one.
/// Either may be the longer one.
pub fn ellipse(drawing: &mut Drawing, centre: Vec3, major: Vec3, minor: f64) -> Result<u32> {
    let (major, minor) = axes(centre, major, minor)?;
    let centre = drawing.point(centre);
    Ok(add(drawing, CurveKind::Ellipse { centre, major, minor, ends: None }))
}

/// Draws a piece of an ellipse. It begins in the direction of `start`, an angle from `major` around the centre as one
/// sees it, and turns by `sweep`, clockwise when below 0.
pub fn ellipse_swept(
    drawing: &mut Drawing,
    centre: Vec3,
    major: Vec3,
    minor: f64,
    start: f64,
    sweep: f64,
) -> Result<u32> {
    let (long_axis, short) = axes(centre, major, minor)?;
    if !(start.is_finite() && sweep.abs() < TAU && sweep.abs() * long_axis.length() > TOUCH) {
        return Err(Error::refused(format!("a piece of an ellipse cannot turn by {sweep} from {start}")));
    }
    let first = major.y.atan2(major.x) + start;
    let ray = |angle: f64| Vec3::new(angle.cos(), angle.sin(), 0.0);
    let (from, to) = if sweep > 0.0 { (first, first + sweep) } else { (first + sweep, first) };
    piece(drawing, centre, long_axis, short, [ray(from), ray(to)])
}

/// Draws a piece of an ellipse counter-clockwise from the direction of one place to that of another, seen from the
/// centre. Both in one direction give the whole ellipse.
pub fn ellipse_between(
    drawing: &mut Drawing,
    centre: Vec3,
    major: Vec3,
    minor: f64,
    [start, end]: [Vec3; 2],
) -> Result<u32> {
    level(&[centre, start, end])?;
    let (major, minor) = axes(centre, major, minor)?;
    let mut ways = [Vec3::X; 2];
    for (way, place) in ways.iter_mut().zip([start, end]) {
        let out = Vec3 { z: 0.0, ..place - centre };
        *way = out.unit().ok_or_else(|| Error::refused("a piece of an ellipse ends in its centre"))?;
    }
    piece(drawing, centre, major, minor, ways)
}

/// The longer axis and half of the shorter one.
fn axes(centre: Vec3, major: Vec3, minor: f64) -> Result<(Vec3, f64)> {
    level(&[centre])?;
    if major.z != 0.0 {
        return Err(Error::refused("the axis of an ellipse leaves the plane of its sketch"));
    }
    let length = long(major.length(), "an ellipse has a radius")?;
    long(minor, "an ellipse has a radius")?;
    if length.max(minor) > THIN * length.min(minor) {
        return Err(Error::refused(format!("an ellipse of {length} by {minor} mm is thinner than 1 to a million")));
    }
    Ok(if minor > length { (left(major) * (minor / length), length) } else { (major, minor) })
}

/// The piece between two directions of length 1.
fn piece(drawing: &mut Drawing, centre: Vec3, major: Vec3, minor: f64, ways: [Vec3; 2]) -> Result<u32> {
    let length = major.length();
    let (x, y) = (major / length, left(major) / length);
    let places = ways.map(|way| {
        let (a, b) = (way.dot(x) / length, way.dot(y) / minor);
        centre + way / a.hypot(b)
    });
    let middle = drawing.point(centre);
    let ends = places.map(|place| drawing.point(place));
    Ok(add(drawing, CurveKind::Ellipse { centre: middle, major, minor, ends: Some(ends) }))
}

/// Draws the conic between two places whose tangents there meet in `apex`. `rho` tells how full it is: its middle lies on
/// the way from the middle between both ends to the apex, after this part of it. 0.5 is a parabola, less a piece of an
/// ellipse, more a hyperbola; near 0 it is almost the straight line, near 1 it almost fills the corner.
///
/// It is exact: a spline of degree 2 with weights. Refused: `rho` that is not between 0 and 1, and places on a line.
pub fn conic(drawing: &mut Drawing, start: Vec3, end: Vec3, apex: Vec3, rho: f64) -> Result<u32> {
    level(&[start, end, apex])?;
    if !(rho > 0.0 && rho < 1.0) {
        return Err(Error::refused(format!("a conic has a fullness between 0 and 1, not {rho}")));
    }
    let (one, two) = (apex - start, end - apex);
    long(one.length(), "a conic has a tangent")?;
    long(two.length(), "a conic has a tangent")?;
    if one.cross(two).length() <= STRAIGHT * one.length() * two.length() || (end - start).length() <= TOUCH {
        return Err(Error::refused("the ends of a conic and the corner of its tangents lie on a line"));
    }
    let points = [start, apex, end].map(|p| Vec3 { z: start.z, ..p }).to_vec();
    let weights = vec![1.0, rho / (1.0 - rho), 1.0];
    let spline = Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, weights };
    let curve = Segment { curve: geom::Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 };
    let (first, last) = (drawing.point(start), drawing.point(Vec3 { z: start.z, ..end }));
    Ok(add(drawing, CurveKind::Exact { curve, start: first, end: last }))
}
