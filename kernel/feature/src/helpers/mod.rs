// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Planes, axes, points and places that only help: found on faces, edges, points and bodies that are there already.
//!
//! A plane is a `Frame` with its normal as z, an axis an `Axis`, a place the `Matrix` that takes a body there. Every answer
//! is exact, and where there is none the error says why, with numbers: "the two edges miss each other by 0.3 mm".

mod axis;
mod best;
mod pipe;
mod place;
mod plane;
mod point;
mod runs;
mod slice;

pub use axis::{axis_of, axis_of_curve, axis_square_to, axis_through, where_two_planes_meet};
pub use best::{best_plane, plane_of_edges};
pub use pipe::middle_line;
pub use place::{align, align_axes, from_point_to_point, three_points, two_points};
pub use plane::{
    middle_plane, plane_across, plane_beside, plane_of_two_lines, plane_through, plane_turned, touching,
    touching_at_angle,
};
pub use point::{
    centre_of, centre_of_curve, corner_near, tip_of, where_edge_meets, where_edges_meet, where_planes_meet,
};

use crate::checks::finite;
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};

/// Two directions whose sine is smaller run the same way: at 1 m that is 1e-6 mm.
const PARALLEL: f64 = 1e-9;
/// Things this far apart meet, in millimetres: ten times what the edges of a body may lie beside each other, and the
/// distance at which the curves of a sketch count as joined.
const MEETS: f64 = 1e-5;

/// A direction of length 1, or an error that says whose direction is missing.
fn direction(v: Vec3, what: &str) -> Result<Vec3> {
    v.unit().ok_or_else(|| Error::argument(format!("{what} has no direction")))
}

/// Refuses planes that are made of infinite or missing numbers.
fn sound(plane: &Frame) -> Result<()> {
    let sound = finite(plane.origin) && [plane.x, plane.y, plane.z].iter().all(|v| (v.length() - 1.0).abs() < 1e-9);
    if sound { Ok(()) } else { Err(Error::argument("a plane needs finite numbers and axes of length 1")) }
}

/// A length for the text of an error: twelve digits are enough, and 3 is not written as 2.9999999999999996.
fn mm(length: f64) -> f64 {
    format!("{length:.11e}").parse().unwrap_or(length)
}

/// The frame with these axes. Its callers give directions that are square to each other already.
fn frame(origin: Vec3, z: Vec3, x: Vec3) -> Result<Frame> {
    let found = Frame::new(origin, z, x).filter(|_| finite(origin));
    found.ok_or_else(|| Error::argument("a plane needs a finite place, a normal and a direction in it"))
}

/// The line on which a straight edge lies: a point of it and its direction.
fn straight(edge: &Segment) -> Option<(Vec3, Vec3)> {
    match edge.curve {
        Curve::Line { direction, .. } => {
            let sign = if edge.end < edge.start { -1.0 } else { 1.0 };
            Some((edge.start_point(), direction * sign))
        }
        _ => None,
    }
}

/// Where two endless lines are nearest to each other: a point on each. `None` when they are parallel.
fn nearest_places([p, a]: [Vec3; 2], [q, b]: [Vec3; 2]) -> Option<[Vec3; 2]> {
    let across = a.cross(b);
    let square = across.dot(across);
    if square.sqrt() < PARALLEL {
        return None;
    }
    let way = q - p;
    let on_first = p + a * (way.cross(b).dot(across) / square);
    let on_second = q + b * (way.cross(a).dot(across) / square);
    Some([on_first, on_second])
}
