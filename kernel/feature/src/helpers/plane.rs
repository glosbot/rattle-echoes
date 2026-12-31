// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Planes that only help.

use super::{MEETS, PARALLEL, axis::axis_of, direction, frame, mm, nearest_places, sound, straight};
use crate::checks::finite;
use crate::{Axis, turn};
use geom::{Frame, Segment, Surface};
use num::{Error, Result, Vec3};

/// The plane beside another one, moved along its normal.
pub fn plane_beside(plane: &Frame, distance: f64) -> Result<Frame> {
    sound(plane)?;
    if !distance.is_finite() {
        return Err(Error::argument("a plane beside another one needs a finite distance"));
    }
    Ok(Frame { origin: plane.origin + plane.z * distance, ..*plane })
}

/// A plane turned right-handed around a line, by an angle in radians.
pub fn plane_turned(plane: &Frame, around: &Axis, angle: f64) -> Result<Frame> {
    sound(plane)?;
    let turn = turn(around, angle)?;
    frame(turn.point(plane.origin), turn.vector(plane.z), turn.vector(plane.x))
}

/// The plane through three points: its origin is the first one, x runs towards the second, and seen against the normal the
/// three go around counter-clockwise. Refused when they lie on one line.
pub fn plane_through(points: [Vec3; 3]) -> Result<Frame> {
    let [a, b, c] = points;
    if !points.iter().all(|p| finite(*p)) {
        return Err(Error::argument("a plane through points that are not finite"));
    }
    let along = [b - a, c - b, a - c].into_iter().max_by(|v, w| v.length().total_cmp(&w.length())).unwrap_or(b - a);
    let normal = (b - a).cross(c - a);
    // The height of the triangle over its longest side
    let height = if along.length() > 0.0 { normal.length() / along.length() } else { 0.0 };
    if height <= MEETS.max(PARALLEL * along.length()) {
        let text = format!("three points lie {} mm beside one line, and many planes go through that", mm(height));
        return Err(Error::refused(text));
    }
    frame(a, normal, b - a)
}

/// The plane square to a chain of curves at a distance along it, counted from its start. Its normal runs with the path. In
/// a corner of the path it is square to the piece that ends there.
pub fn plane_across(path: &[Segment], distance: f64) -> Result<Frame> {
    let whole: f64 = path.iter().map(Segment::length).sum();
    if !(distance >= 0.0 && distance <= whole + MEETS) {
        return Err(Error::refused(format!(
            "the path is {} mm long, and the plane is to stand at {distance} mm",
            mm(whole)
        )));
    }
    let mut left = distance;
    for (number, piece) in path.iter().enumerate() {
        let length = piece.length();
        if left > length && number + 1 < path.len() {
            left -= length;
            continue;
        }
        let t = piece.at_length(left.min(length))?;
        let way = piece.curve.tangent(t).ok_or_else(|| Error::refused("the path stands still at this place"))?;
        let way = if piece.end < piece.start { -way } else { way };
        return Frame::around(piece.curve.point(t), way).ok_or_else(|| Error::broken("a path without a direction"));
    }
    Err(Error::argument("a plane across an empty path"))
}

/// All points equally far behind both faces, whose normals point out of the material. Turn one frame around for the other
/// plane. Between two walls of a plate it lies halfway, and so it does between two parallel planes that look the same way.
///
/// The normal is that of the first plane as far as the middle allows. x runs along the line in which the planes meet, and
/// between parallel ones as in the first. The origin lies between the two origins.
pub fn middle_plane(one: &Frame, other: &Frame) -> Result<Frame> {
    sound(one)?;
    sound(other)?;
    let between = (one.origin + other.origin) * 0.5;
    let apart = one.z - other.z;
    if apart.length() < PARALLEL {
        // Halfway along the common normal
        let ways = [one, other].map(|plane| (plane.origin - between).dot(one.z));
        return frame(between + one.z * ((ways[0] + ways[1]) * 0.5), one.z, one.x);
    }
    let normal = direction(apart, "a middle plane")?;
    // How far `between` lies before each of the planes; along the normal the difference shrinks by |n1 - n2|
    let before = [one, other].map(|plane| (between - plane.origin).dot(plane.z));
    let origin = between + normal * ((before[1] - before[0]) / apart.length());
    let shared = one.z.cross(other.z);
    frame(origin, normal, if shared.length() < PARALLEL { one.x } else { shared })
}

/// The plane in which two straight edges lie: they cross, they would cross beyond their ends, or they are parallel. The
/// origin is the start of the first one, x runs along it, and the second one runs or lies towards y.
///
/// Refused: a curved edge, two edges on one line, and edges that miss each other, with the distance.
pub fn plane_of_two_lines(one: &Segment, other: &Segment) -> Result<Frame> {
    let lines = [one, other].map(|edge| {
        straight(edge).filter(|(p, way)| finite(*p) && finite(*way)).ok_or_else(|| {
            Error::refused("a plane through two edges needs straight ones; `plane_of_edges` also takes curves")
        })
    });
    let [first, second] = lines;
    let ((p, a), (q, b)) = (first?, second?);
    let long = [one, other].map(|edge| (edge.end_point() - edge.start_point()).length());
    let beside = |point: Vec3| {
        let way = point - p;
        way - a * way.dot(a)
    };
    let ends = [other.start_point(), other.end_point()].map(beside);
    let far = if ends[0].length() > ends[1].length() { ends[0] } else { ends[1] };
    if far.length() <= MEETS && a.cross(b).length() * long[1].max(1.0) <= MEETS {
        return Err(Error::refused("both edges lie on one line, and many planes go through that"));
    }
    // With a small angle between the lines, their distance tells more about the plane than their directions
    let parallel = a.cross(b).length() * long[0].max(long[1]).max(1.0) <= MEETS;
    let plane = frame(p, if parallel { a.cross(far) } else { a.cross(b) }, a)?;
    let off = [one.start_point(), one.end_point(), other.start_point(), other.end_point()];
    let off = off.iter().map(|point| (*point - p).dot(plane.z).abs()).fold(0.0, f64::max);
    if off > MEETS {
        let gap = nearest_places([p, a], [q, b]).map_or(off, |[on_one, on_other]| (on_one - on_other).length());
        return Err(Error::refused(format!("the two edges miss each other by {} mm, so no plane holds both", mm(gap))));
    }
    Ok(plane)
}

/// Touches a cylinder, cone, ball, ring or spline surface near a point: at the place of the surface that is nearest to it,
/// which becomes the origin. The normal is that of the surface, out of a ball or a ring. x runs along its first direction:
/// around the axis of a round surface.
///
/// Refused where no place is the nearest one (on an axis, in the centre of a ball, in the middle of the tube of a ring), and
/// at the tip of a cone, where the surface has no direction. The surface of a cone goes on behind its tip. A plane touches itself.
pub fn touching(surface: &Surface, at: Vec3) -> Result<Frame> {
    if !finite(at) {
        return Err(Error::argument("a touching plane at a point that is not finite"));
    }
    if let Some(text) = undecided(surface, at) {
        return Err(Error::refused(text));
    }
    let foot = surface.nearest(at);
    let known = surface.derivatives(foot.u, foot.v);
    let normal = surface.normal(foot.u, foot.v);
    let normal = normal.ok_or_else(|| Error::refused("the surface has a tip there, and no plane touches it"))?;
    // At the pole of a ball nothing moves along u
    let along = if known.u.length() > MEETS { known.u } else { known.v };
    frame(known.point, normal, along)
}

/// Why no single place of a surface is nearest to a point.
fn undecided(surface: &Surface, at: Vec3) -> Option<String> {
    let axis = |frame: &Frame| {
        let local = frame.local(at);
        (local.x.hypot(local.y), local.z)
    };
    match surface {
        Surface::Plane { .. } | Surface::Spline(_) => None,
        Surface::Cylinder { frame, .. } => (axis(frame).0 <= MEETS)
            .then(|| "the point lies on the axis of the cylinder, equally far from all sides".to_string()),
        Surface::Cone { frame, radius, half_angle } => {
            // From the tip along the wall, and from the tip to the point itself
            let from_tip = (surface.nearest(at).v + radius / half_angle.tan()) / half_angle.cos();
            let (out, height) = axis(frame);
            if from_tip.abs() <= MEETS || out.hypot(height + radius / half_angle.tan()) <= MEETS {
                return Some("the cone has its tip there, and no plane touches a tip".to_string());
            }
            (out <= MEETS).then(|| "the point lies on the axis of the cone, equally far from all sides".to_string())
        }
        Surface::Sphere { frame, .. } => {
            ((at - frame.origin).length() <= MEETS).then(|| "the point is the centre of the ball".to_string())
        }
        Surface::Torus { frame, major, .. } => {
            let (out, height) = axis(frame);
            if out <= MEETS {
                return Some("the point lies on the axis of the ring, equally far from all sides".into());
            }
            ((out - major).hypot(height) <= MEETS)
                .then(|| "the point lies in the middle of the tube of the ring, equally far from all sides".to_string())
        }
    }
}

/// Touches a cylinder or cone where its normal has this angle to a direction, counted right-handed around the axis, in
/// radians. Of the direction only the part square to the axis counts. The plane holds a whole line of the wall; the origin
/// is on that line, at the height of the origin of the surface. x runs around the axis, y along the wall.
pub fn touching_at_angle(surface: &Surface, from: Vec3, angle: f64) -> Result<Frame> {
    if !matches!(surface, Surface::Cylinder { .. } | Surface::Cone { .. }) {
        return Err(Error::refused("only cylinders and cones have a touching plane for each angle around their axis"));
    }
    let axis = axis_of(surface)?;
    let level = from - axis.direction * from.dot(axis.direction);
    if !(finite(from) && angle.is_finite()) || level.length() <= PARALLEL * from.length() {
        return Err(Error::refused("the direction from which the angle counts runs along the axis"));
    }
    let start = direction(level, "the start of the angle")?;
    let out = turn(&axis, angle)?.vector(start);
    let Surface::Cone { radius, half_angle, .. } = surface else {
        let Surface::Cylinder { radius, .. } = surface else { return Err(Error::broken("a round wall")) };
        return frame(axis.origin + out * *radius, out, axis.direction.cross(out));
    };
    let (sin, cos) = half_angle.sin_cos();
    frame(axis.origin + out * *radius, out * cos - axis.direction * sin, axis.direction.cross(out))
}
