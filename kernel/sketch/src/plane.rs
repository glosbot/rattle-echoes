// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves as a sketch plane sees them.

use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// Points up to this far apart count as one, and curves up to this far off the plane lie in it, in millimetres. The
/// same limit as in `area2d`, so that curves which close an area there also make a chain here.
pub(crate) const TOUCH: f64 = 1e-5;

/// A plane whose z axis has more than this along the z axis of the component is level (less than a tenth of a degree
/// off). Beyond it the level direction in the plane gets lost in rounding, so x takes its place.
const LEVEL: f64 = 0.999999;

/// Nothing that is drawn lies farther from the origin than this or is larger, in millimetres. A thousand kilometres:
/// beyond it the sums of areas and lengths lose their meaning.
pub(crate) const REACH: f64 = 1e9;

/// Whether a place is made of numbers and lies within [`REACH`].
pub(crate) fn near(p: Vec3) -> bool {
    p.x.abs() <= REACH && p.y.abs() <= REACH && p.z.abs() <= REACH
}

/// Whether a plane that a user gives stands somewhere and its axes are numbers.
pub(crate) fn given_plane(place: &Frame) -> Result<()> {
    let axes = [place.x, place.y, place.z].iter().all(|axis| near(*axis));
    if near(place.origin) && axes {
        Ok(())
    } else {
        Err(Error::refused(format!("the plane of an area has a number that is none, or reaches beyond {REACH:e} mm")))
    }
}

/// A place that a user gives.
pub(crate) fn given(p: Vec3) -> Result<()> {
    if near(p) {
        Ok(())
    } else {
        Err(Error::refused(format!("a place is not a number, or lies farther than {REACH:e} mm from the origin")))
    }
}

pub(crate) fn line(from: Vec3, to: Vec3) -> Result<Segment> {
    let way = to - from;
    let direction = way.unit().ok_or_else(|| Error::refused("a line needs two different points"))?;
    Ok(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() })
}

/// The same piece in the coordinates of a frame. Radii and parameters keep every bit, so a point of the edge is found
/// again under the same parameter.
pub(crate) fn seen_from(place: &Frame, segment: &Segment) -> Segment {
    let point = |p: Vec3| place.local(p);
    let vector = |v: Vec3| Vec3::new(v.dot(place.x), v.dot(place.y), v.dot(place.z));
    let turned = |f: &Frame| Frame { origin: point(f.origin), x: vector(f.x), y: vector(f.y), z: vector(f.z) };
    let curve = match &segment.curve {
        Curve::Line { origin, direction } => Curve::Line { origin: point(*origin), direction: vector(*direction) },
        Curve::Circle { frame, radius } => Curve::Circle { frame: turned(frame), radius: *radius },
        Curve::Ellipse { frame, major, minor } => Curve::Ellipse { frame: turned(frame), major: *major, minor: *minor },
        Curve::Spline(spline) => with_points(spline, point),
    };
    Segment { curve, ..*segment }
}

/// Whether the piece runs level, in the plane z = 0 or beside it.
pub(crate) fn is_level(segment: &Segment) -> bool {
    let height = segment.start_point().z;
    segment.to_spline().points.iter().all(|p| (p.z - height).abs() <= TOUCH)
}

/// The piece without its last digits off the plane z = 0; `None` when it leaves the plane.
pub(crate) fn flat(segment: &Segment) -> Option<Segment> {
    // Only the piece counts: the rest of a circle with a radius of ten metres is far away and may leave the plane.
    let lies = segment.to_spline().points.iter().all(|p| p.z.abs() <= TOUCH);
    if !lies {
        return None;
    }
    let down = |v: Vec3| Vec3 { z: 0.0, ..v };
    let laid = |frame: &Frame| Frame::new(down(frame.origin), Vec3::Z * frame.z.z.signum(), down(frame.x));
    let curve = match &segment.curve {
        Curve::Line { origin, direction } => Curve::Line { origin: down(*origin), direction: down(*direction).unit()? },
        Curve::Circle { frame, radius } => Curve::Circle { frame: laid(frame)?, radius: *radius },
        Curve::Ellipse { frame, major, minor } => Curve::Ellipse { frame: laid(frame)?, major: *major, minor: *minor },
        Curve::Spline(spline) => with_points(spline, down),
    };
    Some(Segment { curve, ..*segment })
}

fn with_points(spline: &Spline, place: impl Fn(Vec3) -> Vec3) -> Curve {
    let points = spline.points.iter().map(|&p| place(p)).collect();
    Curve::Spline(Arc::new(Spline {
        degree: spline.degree,
        knots: spline.knots.clone(),
        points,
        weights: spline.weights.clone(),
    }))
}

/// The frame on the plane through a point, `out` its z axis with length 1. It begins in the point of the plane that is
/// nearest to the origin, its x axis runs level, along x on a level plane, and it is [`upright`].
pub(crate) fn place_on(point: Vec3, out: Vec3) -> Result<Frame> {
    let level = if out.z.abs() > LEVEL { Vec3::X } else { Vec3::Z.cross(out) };
    let frame = Frame::new(out * point.dot(out), out, level);
    frame.map(upright).ok_or_else(|| Error::broken("a plane has no direction"))
}

/// Of a frame and the same one turned by half a turn around its normal, the one whose y axis does not point backwards.
/// It does when the largest component of y is negative. Of two that are equally large, z counts before y and y before
/// x.
///
/// This is how a sketch gets its axes on a plane that was made: on a face, on a plane turned around a line and on one
/// through three points. Take the axes that come out of the making, then this. Files that Fusion wrote show it for
/// four planes:
///
/// - The plane z = 0 turned over, around x and around y: x runs along -x and y along y. Texts stand on both.
/// - The plane x = 0 turned by 75 and by 85 degrees around z: x runs along z and y towards (sin, -cos, 0) of the angle.
///   Windows through a wall lie that way. The opposite window is a copy, so the axes could also be half a turn around z
///   further.
///
/// A generator of parts that was written for Fusion needs the same axes beside a face that looks down. On all other
/// planes the rule is assumed. Others fit these cases too: the first component of y that is not zero, or the sum of all
/// three, in place of the largest.
///
/// It does not hold for the planes of the origin and for planes beside them. There Fusion's y axis on the plane y = 0
/// runs along -z. So a file would speak against the rule in which that plane, turned by a small angle, still has y near
/// -z.
pub fn upright(frame: Frame) -> Frame {
    if points_back(frame.y) { Frame { x: -frame.x, y: -frame.y, ..frame } } else { frame }
}

/// Components of a direction that differ by less than this are equally large.
const EQUAL: f64 = 1e-6;

fn points_back(direction: Vec3) -> bool {
    let mut largest = direction.z;
    for component in [direction.y, direction.x] {
        if component.abs() > largest.abs() + EQUAL {
            largest = component;
        }
    }
    largest < 0.0
}
