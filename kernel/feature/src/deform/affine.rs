// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What an affine change makes of curves and surfaces, exactly.
//!
//! Lines stay lines and planes stay planes. A circle becomes an ellipse, or a circle where both directions across its axis
//! grow alike. A cylinder or a cone stays one when the directions across its axis grow alike and the axis stays square
//! to them. Every other round surface is a spline with weights, and a spline follows with its points.

use crate::checks::missing;
use body::measure::Patch;
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// By this share of their length two directions may differ from being equally long, or square to each other.
const EVEN: f64 = 1e-12;

/// Whether two directions still stand across each other and have grown by the same factor, which is given.
fn even(matrix: &Matrix, x: Vec3, y: Vec3) -> Option<f64> {
    let (a, b) = (matrix.vector(x), matrix.vector(y));
    let size = a.length();
    ((b.length() - size).abs() < EVEN * size && a.dot(b).abs() < EVEN * size * size).then_some(size)
}

/// The curve where the matrix puts it, walked in the same direction.
pub(crate) fn curve(edge: &Segment, matrix: &Matrix) -> Result<Segment> {
    if let Some(moved) = edge.moved(matrix) {
        return Ok(moved);
    }
    Ok(match &edge.curve {
        Curve::Line { .. } => {
            let (from, to) = (matrix.point(edge.start_point()), matrix.point(edge.end_point()));
            let direction = (to - from).unit().ok_or_else(|| Error::refused("an edge without a length"))?;
            Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() }
        }
        Curve::Circle { frame, radius } => ellipse(edge, matrix, frame, [*radius; 2])?,
        Curve::Ellipse { frame, major, minor } => ellipse(edge, matrix, frame, [*major, *minor])?,
        Curve::Spline(spline) => {
            Segment { curve: Curve::Spline(Arc::new(spline.moved(matrix))), start: edge.start, end: edge.end }
        }
    })
}

/// A circle or an ellipse after the change: a cos t + b sin t with any two directions a and b is an ellipse again, whose
/// half axes lie where the length of that sum is largest and smallest (the two are conjugate half diameters).
fn ellipse(edge: &Segment, matrix: &Matrix, frame: &Frame, [major, minor]: [f64; 2]) -> Result<Segment> {
    let flat = || Error::refused("an edge that the change makes flat");
    let (a, b) = (matrix.vector(frame.x * major), matrix.vector(frame.y * minor));
    let origin = matrix.point(frame.origin);
    if let (Some(size), true) = (even(matrix, frame.x, frame.y), major == minor) {
        let (x, y) = (a.unit().ok_or_else(flat)?, b.unit().ok_or_else(flat)?);
        let frame = Frame { origin, x, y, z: x.cross(y) };
        return Ok(Segment { curve: Curve::Circle { frame, radius: major * size }, start: edge.start, end: edge.end });
    }
    // The largest length lies at the half of this angle, since |sum|² = (a² + b²)/2 + (a² - b²)/2 cos 2t + ab sin 2t
    let turn = 0.5 * (2.0 * a.dot(b)).atan2(a.dot(a) - b.dot(b));
    let (sin, cos) = turn.sin_cos();
    let (long, short) = (a * cos + b * sin, b * cos - a * sin);
    let x = long.unit().ok_or_else(flat)?;
    let y = (short - x * short.dot(x)).unit().ok_or_else(flat)?;
    let frame = Frame { origin, x, y, z: x.cross(y) };
    let (start, end) = (edge.start - turn, edge.end - turn);
    Ok(Segment { curve: Curve::Ellipse { frame, major: long.length(), minor: short.length() }, start, end })
}

/// The surface of a face where the matrix puts it. Its normal points to the same side as before, also in a mirror. A
/// round surface that becomes a spline reaches as far as the face.
pub(crate) fn surface(patch: &Patch, matrix: &Matrix) -> Result<Surface> {
    let old = patch.surface();
    if let Some(moved) = old.moved(matrix) {
        return Ok(moved);
    }
    match old {
        Surface::Plane { frame } => return plane(frame, matrix),
        Surface::Spline(spline) => return Ok(spline_moved(spline, matrix)),
        Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => {
            if let Some(kept) = round_wall(old, frame, matrix) {
                return Ok(kept);
            }
        }
        Surface::Sphere { .. } | Surface::Torus { .. } => {}
    }
    let [(from, to), (low, high)] = patch.range()?;
    Ok(spline_moved(&turned(old, (from, to.min(from + TAU)), (low, high))?, matrix))
}

fn plane(frame: &Frame, matrix: &Matrix) -> Result<Surface> {
    let (x, y) = (matrix.vector(frame.x), matrix.vector(frame.y));
    let normal = if matrix.determinant() < 0.0 { y.cross(x) } else { x.cross(y) };
    let placed = Frame::new(matrix.point(frame.origin), normal, x);
    Ok(Surface::Plane { frame: placed.ok_or_else(|| Error::broken("a plane without a direction"))? })
}

fn spline_moved(spline: &SplineSurface, matrix: &Matrix) -> Surface {
    let moved = spline.moved(matrix);
    Surface::Spline(Arc::new(if matrix.determinant() < 0.0 { moved.reversed_u() } else { moved }))
}

/// A cylinder or cone that stays one.
fn round_wall(old: &Surface, frame: &Frame, matrix: &Matrix) -> Option<Surface> {
    let factor = even(matrix, frame.x, frame.y)?;
    let axis = matrix.vector(frame.z);
    let along = axis.length();
    let (x, across) = (matrix.vector(frame.x) / factor, matrix.vector(frame.y) / factor);
    if x.dot(axis).abs().max(across.dot(axis).abs()) > EVEN * along {
        return None;
    }
    let placed = Frame::new(matrix.point(frame.origin), axis, x)?;
    match old {
        Surface::Cylinder { radius, .. } => Some(Surface::Cylinder { frame: placed, radius: radius * factor }),
        Surface::Cone { radius, half_angle, .. } => Some(Surface::Cone {
            frame: placed,
            radius: radius * factor,
            half_angle: (half_angle.tan() * factor / along).atan(),
        }),
        _ => None,
    }
}

/// A piece of a round surface as the spline that its line or arc at the first u makes when it is turned.
fn turned(surface: &Surface, (from, to): (f64, f64), (low, high): (f64, f64)) -> Result<SplineSurface> {
    let (frame, line) = match surface {
        Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => {
            let (a, b) = (surface.point(from, low), surface.point(from, high));
            let direction = (b - a).unit().ok_or_else(|| Error::broken("a round wall without a height"))?;
            (frame, Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
        }
        Surface::Sphere { frame, radius } | Surface::Torus { frame, minor: radius, .. } => {
            let out = frame.x * from.cos() + frame.y * from.sin();
            let middle = if let Surface::Torus { major, .. } = surface { out * *major } else { Vec3::ZERO };
            let across = Frame { origin: frame.origin + middle, x: out, y: frame.z, z: out.cross(frame.z) };
            let curve = Curve::Circle { frame: across, radius: *radius };
            (frame, Segment { curve, start: low, end: high.min(low + TAU) })
        }
        _ => return Err(missing("an uneven change of this surface")),
    };
    Ok(SplineSurface::revolved(&line.to_spline(), frame, 0.0, to - from))
}
