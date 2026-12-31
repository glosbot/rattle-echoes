// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a body goes when some of its points, faces or axes are to lie on others. All of it only moves and turns.

use super::{MEETS, mm};
use crate::Axis;
use crate::checks::finite;
use geom::Frame;
use num::{Error, Matrix, Result, Vec3};

/// Moves the first point onto the second, without a turn.
pub fn from_point_to_point(from: Vec3, to: Vec3) -> Matrix {
    Matrix { origin: to - from, ..Matrix::IDENTITY }
}

/// The first point goes onto the first, the second onto the line through both, on the side of the second. The body turns by
/// the smallest angle that does it. When both ways run against each other it is half a turn, around an axis that is x as far
/// as x is square to the way, or else y.
///
/// Refused when two points of a pair are less than 0.00001 mm apart. How far the second point stays from its goal is the
/// difference between the two distances.
pub fn two_points(from: [Vec3; 2], to: [Vec3; 2]) -> Result<Matrix> {
    let ways = [way(from)?, way(to)?];
    along(from[0], to[0], ways)
}

/// The first point goes onto the first, the second onto the line through the first two, and the third into the plane of
/// all three, on the side of the third. Refused when three points lie on one line.
pub fn three_points(from: [Vec3; 3], to: [Vec3; 3]) -> Result<Matrix> {
    let [from, to] = [super::plane_through(from)?, super::plane_through(to)?];
    Ok(onto(&from, &to))
}

/// The faces lie against each other, or look the same way when `flush`; then turned around the normal by an angle, in
/// radians and right-handed around the normal of `to`. The origins lie on each other. Before that turn the x axes of both
/// faces run the same way.
///
/// Both frames have axes of length 1 at right angles, right-handed, as every `Frame` that this kernel makes.
pub fn align(from: &Frame, to: &Frame, flush: bool, angle: f64) -> Matrix {
    let (sin, cos) = angle.sin_cos();
    let x = to.x * cos + to.y * sin;
    let z = if flush { to.z } else { -to.z };
    onto(from, &Frame { origin: to.origin, x, y: z.cross(x), z })
}

/// One axis goes onto another, its origin onto the origin, in the same direction or, unless `flush`, in the opposite one,
/// as a screw comes into a hole whose axis points out of it. The body turns by the smallest angle, as in `two_points`.
pub fn align_axes(from: &Axis, to: &Axis, flush: bool) -> Result<Matrix> {
    let ways = [from, to].map(|axis| axis.direction);
    if !(finite(from.origin) && finite(to.origin) && ways.iter().all(|way| (way.length() - 1.0).abs() < 1e-9)) {
        return Err(Error::argument("axes need a finite place and a direction of length 1"));
    }
    along(from.origin, to.origin, [ways[0], if flush { ways[1] } else { -ways[1] }])
}

fn way([a, b]: [Vec3; 2]) -> Result<Vec3> {
    let way = b - a;
    if !(finite(a) && finite(b)) {
        return Err(Error::argument("a body cannot go to points that are not finite"));
    }
    let length = way.length();
    if length <= MEETS {
        return Err(Error::refused(format!("two points that give a direction are only {} mm apart", mm(length))));
    }
    way.unit().ok_or_else(|| Error::broken("a way without a direction"))
}

/// Puts one point onto another and one direction onto another, with the smallest turn.
fn along(from: Vec3, to: Vec3, [one, other]: [Vec3; 2]) -> Result<Matrix> {
    let mut hinge = one.cross(other);
    if hinge.length() < 1e-12 {
        // Any line square to both will do, but always the same one
        hinge = if one.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
        hinge = hinge - one * hinge.dot(one);
    }
    // The hinge is x of both frames, so all that turns is one direction into the other
    let frames = [(from, one), (to, other)].map(|(origin, way)| Frame::new(origin, way, hinge));
    let [Some(from), Some(to)] = frames else { return Err(Error::broken("two directions without a hinge")) };
    Ok(onto(&from, &to))
}

/// Takes one frame to another.
pub(super) fn onto(from: &Frame, to: &Frame) -> Matrix {
    let put = |v: Vec3| to.vector(Vec3::new(v.dot(from.x), v.dot(from.y), v.dot(from.z)));
    let (x, y, z) = (put(Vec3::X), put(Vec3::Y), put(Vec3::Z));
    let turned = x * from.origin.x + y * from.origin.y + z * from.origin.z;
    Matrix { x, y, z, origin: to.origin - turned }
}
