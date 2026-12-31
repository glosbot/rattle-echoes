// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Axes that only help.

use super::{MEETS, PARALLEL, direction, mm, sound};
use crate::Axis;
use crate::checks::finite;
use geom::{Curve, Frame, Surface};
use num::{Error, Result, Vec3};

/// The axis of a cylinder, a cone or a ring. Its origin and direction are those of the surface. Refused for a plane, for a
/// ball, which turns around every line through its centre, and for a free surface.
pub fn axis_of(surface: &Surface) -> Result<Axis> {
    match surface {
        Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } | Surface::Torus { frame, .. } => {
            Ok(Axis { origin: frame.origin, direction: frame.z })
        }
        Surface::Plane { .. } => Err(Error::refused("a flat face has no axis")),
        Surface::Sphere { .. } => {
            Err(Error::refused("a ball has no axis of its own: every line through its centre is one"))
        }
        Surface::Spline(_) => Err(Error::refused("a free surface has no axis")),
    }
}

/// The axis of a circle or an ellipse, square to it through its centre, and of a line the line itself. Refused for a spline.
pub fn axis_of_curve(curve: &Curve) -> Result<Axis> {
    match curve {
        Curve::Line { origin, direction } => Ok(Axis { origin: *origin, direction: *direction }),
        Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } => {
            Ok(Axis { origin: frame.origin, direction: frame.z })
        }
        Curve::Spline(_) => Err(Error::refused("a free curve has no axis")),
    }
}

/// The axis from one point through another. Refused when they are less than 0.00001 mm apart.
pub fn axis_through(from: Vec3, to: Vec3) -> Result<Axis> {
    let way = to - from;
    if !(finite(from) && finite(to)) {
        return Err(Error::argument("an axis through points that are not finite"));
    }
    if way.length() <= MEETS {
        return Err(Error::refused(format!("the two points of an axis are only {} mm apart", mm(way.length()))));
    }
    Ok(Axis { origin: from, direction: direction(way, "an axis")? })
}

/// The axis square to a surface at the place nearest to a point, pointing with the normal of the surface. Refused where
/// `touching` is.
pub fn axis_square_to(surface: &Surface, at: Vec3) -> Result<Axis> {
    let plane = super::touching(surface, at)?;
    Ok(Axis { origin: plane.origin, direction: plane.z })
}

/// The line that two planes share. It runs along the cross product of their normals; its origin is the point of it that is
/// nearest to the middle between the two origins. Refused for parallel planes, with their distance.
pub fn where_two_planes_meet(one: &Frame, other: &Frame) -> Result<Axis> {
    sound(one)?;
    sound(other)?;
    let across = one.z.cross(other.z);
    if across.length() < PARALLEL {
        let gap = (other.origin - one.origin).dot(one.z).abs();
        return Err(Error::refused(format!(
            "the two planes are parallel, {} mm apart, and share no single line",
            mm(gap)
        )));
    }
    // Counted from a point close to both, so that nothing is lost far away from the origin
    let near = (one.origin + other.origin) * 0.5;
    let [a, b] = [one, other].map(|plane| (plane.origin - near).dot(plane.z));
    let shift = (other.z.cross(across) * a + across.cross(one.z) * b) / across.dot(across);
    Ok(Axis { origin: near + shift, direction: direction(across, "the line of two planes")? })
}
