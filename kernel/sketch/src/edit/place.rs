// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves in another place: moved, turned, mirrored, scaled and stretched, as copies or themselves.

use super::piece::Run;
use crate::drawing::sound;
use crate::plane::{REACH, given};
use crate::solver::Entity;
use crate::{Curve, CurveKind, Drawing};
use geom::{Frame, Segment};
use num::{Error, Matrix, Result, Vec3};
use std::sync::Arc;

/// A copy of a point that would lie so near to the point itself, in millimetres, is that point.
const SAME: f64 = 1e-9;
/// Axes that are longer or shorter by less than this part are equal.
const EVEN: f64 = 1e-12;

/// What a copy has made: every original with its copy.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Copies {
    /// Numbers of curves.
    pub curves: Vec<(u32, u32)>,
    /// Numbers of points. A point that the matrix leaves where it is has no copy: the new curves hang on it too.
    pub points: Vec<(u32, u32)>,
}

/// The matrix that turns around a point of the plane by an angle, in radians, counter-clockwise.
pub fn turning(centre: Vec3, angle: f64) -> Matrix {
    let (sin, cos) = angle.sin_cos();
    around(centre, Vec3::new(cos, sin, 0.0), Vec3::new(-sin, cos, 0.0))
}

/// The matrix that makes everything larger from a point on, by one factor along x and one along y. A factor below 0
/// mirrors.
pub fn scaling(centre: Vec3, [x, y]: [f64; 2]) -> Matrix {
    around(centre, Vec3::X * x, Vec3::Y * y)
}

/// The matrix that mirrors at the line through two places of the plane.
pub(super) fn mirroring(a: Vec3, b: Vec3) -> Result<Matrix> {
    let way = Vec3 { z: 0.0, ..b - a }.unit().ok_or_else(|| Error::refused("a mirror line needs a length"))?;
    let (cos, sin) = (way.x * way.x - way.y * way.y, 2.0 * way.x * way.y);
    Ok(around(a, Vec3::new(cos, sin, 0.0), Vec3::new(sin, -cos, 0.0)))
}

/// The axes go to `x` and `y`, and the centre stays.
fn around(centre: Vec3, x: Vec3, y: Vec3) -> Matrix {
    let still = Matrix { x, y, ..Matrix::IDENTITY };
    Matrix { origin: centre - still.vector(centre), ..still }
}

/// Draws copies of curves with their points, and of single points, where a matrix puts them: moved, turned, mirrored,
/// scaled, or stretched in one direction. Copies of curves that share a point share its copy. A copy of a reference curve
/// follows no body: it is an ordinary curve.
///
/// A circle that is stretched becomes an ellipse. A fitted spline keeps its points and its kind when it is only moved,
/// turned or mirrored; larger or smaller it becomes the exact curve, because the spline through points twice as far apart
/// is not twice as large.
///
/// Refused: what is not there, a matrix that leads out of the plane or squeezes it into a line. Missing: stretching
/// curves beside the plane of the sketch.
pub fn copy(drawing: &mut Drawing, what: &[Entity], by: &Matrix) -> Result<Copies> {
    let points = named(drawing, what)?;
    let curves = drawn(drawing, what, by)?;
    let mut copies = Copies::default();
    for point in points {
        let old = drawing.points[point as usize];
        let new = by.point(old);
        let number = if (new - old).length() <= SAME { point } else { drawing.point(new) };
        copies.points.push((point, number));
    }
    let first = drawing.curves.len();
    for (number, mut kind) in curves {
        renumber(&mut kind, |point| copies.points.iter().find(|(own, _)| *own == point).map_or(point, |copy| copy.1));
        let construction = drawing.curves[number as usize].construction;
        drawing.curves.push(Curve { kind, construction, reference: false });
        copies.curves.push((number, drawing.curves.len() as u32 - 1));
    }
    copies.points.retain(|(own, copy)| own != copy);
    drop_unused(drawing, what, &mut copies, first);
    Ok(copies)
}

/// Copies of the inner points of a spline that has become an exact curve hang on nothing.
fn drop_unused(drawing: &mut Drawing, what: &[Entity], copies: &mut Copies, first: usize) {
    // Only the new curves can hang on a new point. To look through all of them makes a long pattern quadratic.
    let used: Vec<u32> = drawing.curves[first..].iter().flat_map(|curve| curve.kind.points()).collect();
    copies.points.retain(|&(own, copy)| {
        let stays = own == copy || used.contains(&copy) || what.contains(&Entity::Point(own as usize));
        if !stays {
            drawing.gone.push(copy);
        }
        stays
    });
}

/// Puts curves with their points, and single points, where a matrix puts them, and gives what went: points of a spline
/// that has become an exact curve. A line or a spline through points that hangs on one of the moved points without being
/// among `what` follows it. Everything else is as [`copy`] says.
///
/// Refused too: a reference curve. Missing too: another curve that hangs on a moved point without being among `what`.
pub fn place(drawing: &mut Drawing, what: &[Entity], by: &Matrix) -> Result<Vec<Entity>> {
    let points = named(drawing, what)?;
    let curves = drawn(drawing, what, by)?;
    if curves.iter().any(|(number, _)| drawing.curves[*number as usize].reference) {
        return Err(Error::refused("a reference curve stays where the edge is that it comes from"));
    }
    for (number, curve) in drawing.curves.iter().enumerate() {
        let follows = match &curve.kind {
            _ if curve.reference => false,
            CurveKind::Line { .. } | CurveKind::Control { .. } | CurveKind::Circle { .. } => true,
            CurveKind::Fitted { directions, .. } => *directions == [None, None],
            _ => false,
        };
        let hangs = curve.kind.points().iter().any(|point| points.contains(point));
        if hangs && !follows && !what.contains(&Entity::Curve(number)) {
            return Err(Error::missing("moving a part of the points of a curve that cannot follow", "sketch"));
        }
    }
    for point in points {
        drawing.points[point as usize] = by.point(drawing.points[point as usize]);
    }
    let mut gone = Vec::new();
    for (number, kind) in curves {
        drawing.become_kind(number, kind, &mut gone);
    }
    gone.retain(|point| !what.contains(point));
    Ok(gone)
}

/// The points that `what` names and hangs on, each once.
fn named(drawing: &Drawing, what: &[Entity]) -> Result<Vec<u32>> {
    let mut points = Vec::new();
    for &own in what {
        if !drawing.has(own) {
            return Err(Error::refused(format!("{own:?} cannot be moved or copied: the drawing does not have it")));
        }
        match own {
            Entity::Point(number) => points.push(number as u32),
            Entity::Curve(number) => points.extend(drawing.curves[number].kind.points()),
        }
    }
    points.sort_unstable();
    points.dedup();
    Ok(points)
}

/// The curves among `what`, each once, with the shape that the matrix gives them. They still name the old points.
fn drawn(drawing: &Drawing, what: &[Entity], by: &Matrix) -> Result<Vec<(u32, CurveKind)>> {
    let flat = by.x.z == 0.0 && by.y.z == 0.0 && by.z == Vec3::Z;
    let numbers = [by.x, by.y, by.origin].iter().all(|v| v.x.is_finite() && v.y.is_finite() && v.z.is_finite());
    let area = by.x.cross(by.y).z;
    if !flat || !numbers || area.abs() <= 1e-12 * by.x.length() * by.y.length() || area == 0.0 {
        return Err(Error::refused("a sketch can only be moved, turned, mirrored and scaled in its plane"));
    }
    let mut curves: Vec<(u32, CurveKind)> = Vec::new();
    for own in what {
        if let Entity::Curve(number) = *own
            && curves.iter().all(|(known, _)| *known as usize != number)
        {
            curves.push((number as u32, changed(drawing, number as u32, by)?));
        }
    }
    // Nothing may land where nothing can be drawn.
    for point in named(drawing, what)? {
        given(by.point(drawing.points[point as usize]))?;
    }
    for (number, kind) in &curves {
        let fits = match kind {
            CurveKind::Circle { radius, .. } => *radius <= REACH,
            CurveKind::Ellipse { major, minor, .. } => major.length() <= REACH && *minor <= REACH,
            CurveKind::Exact { curve, .. } => sound(*number, curve.clone()).is_ok(),
            _ => true,
        };
        if !fits {
            return Err(Error::refused(format!("curve {number} would reach beyond {REACH:e} mm")));
        }
    }
    Ok(curves)
}

fn changed(drawing: &Drawing, number: u32, by: &Matrix) -> Result<CurveKind> {
    let kind = &drawing.curves[number as usize].kind;
    let turned = by.x.cross(by.y).z < 0.0;
    let size = by.x.length();
    let even = (by.y.length() - size).abs() <= EVEN * size && by.x.dot(by.y).abs() <= EVEN * size * size;
    let rigid = even && (size - 1.0).abs() <= EVEN;
    let sorted = |start: u32, end: u32| if turned { (end, start) } else { (start, end) };
    // Whole circles and arcs, stretched: two radii at a right angle of the circle lead to the new axes.
    let oval = |x: Vec3, y: Vec3| axes(by.vector(x), by.vector(y));
    Ok(match kind {
        CurveKind::Line { .. } | CurveKind::Control { .. } => kind.clone(),
        CurveKind::Circle { centre, radius } if even => CurveKind::Circle { centre: *centre, radius: radius * size },
        CurveKind::Circle { centre, radius } => {
            let (major, minor) = oval(Vec3::X * *radius, Vec3::Y * *radius);
            CurveKind::Ellipse { centre: *centre, major, minor, ends: None }
        }
        CurveKind::Arc { centre, start, end } => {
            let (first, last) = sorted(*start, *end);
            if even {
                CurveKind::Arc { centre: *centre, start: first, end: last }
            } else {
                let radius = (drawing.points[*start as usize] - drawing.points[*centre as usize]).length();
                let (major, minor) = oval(Vec3::X * radius, Vec3::Y * radius);
                CurveKind::Ellipse { centre: *centre, major, minor, ends: Some([first, last]) }
            }
        }
        CurveKind::Ellipse { centre, major, minor, ends } => {
            let across = Vec3::new(-major.y, major.x, 0.0) * (*minor / major.length());
            let (long, short) = if even { (by.vector(*major), minor * size) } else { oval(*major, across) };
            let ends = ends.map(|[start, end]| <[u32; 2]>::from(sorted(start, end)));
            CurveKind::Ellipse { centre: *centre, major: long, minor: short, ends }
        }
        CurveKind::Fitted { points, closed, directions } if rigid => CurveKind::Fitted {
            points: points.clone(),
            closed: *closed,
            directions: directions.map(|direction| direction.map(|way| by.vector(way))),
        },
        CurveKind::Fitted { points, .. } => {
            let run = Run::of(drawing, number)?;
            let first = points[0];
            let ends = run.ends.unwrap_or([first, first]);
            CurveKind::Exact { curve: moved(&run.segment, by)?, start: ends[0], end: ends[1] }
        }
        CurveKind::Exact { curve, start, end } => {
            CurveKind::Exact { curve: moved(curve, by)?, start: *start, end: *end }
        }
        CurveKind::Gone => return Err(Error::broken("an erased curve has no shape")),
    })
}

/// The longer axis and half of the shorter one, of the ellipse x cos t + y sin t.
fn axes(x: Vec3, y: Vec3) -> (Vec3, f64) {
    // Where the distance from the centre is largest: Rytz's axes, with the angle doubled.
    let t = (2.0 * x.dot(y)).atan2(x.dot(x) - y.dot(y)) / 2.0;
    let (sin, cos) = t.sin_cos();
    let (one, two) = (x * cos + y * sin, y * cos - x * sin);
    if one.length() >= two.length() { (one, two.length()) } else { (two, one.length()) }
}

/// An exact piece where a matrix puts it, walked in the same direction.
fn moved(piece: &Segment, by: &Matrix) -> Result<Segment> {
    if let Some(moved) = piece.moved(by) {
        return Ok(moved);
    }
    Ok(match &piece.curve {
        geom::Curve::Line { .. } => {
            let (start, end) = (by.point(piece.start_point()), by.point(piece.end_point()));
            crate::plane::line(start, end)?
        }
        geom::Curve::Spline(spline) => {
            Segment { curve: geom::Curve::Spline(Arc::new(spline.moved(by))), ..piece.clone() }
        }
        geom::Curve::Circle { frame, radius } => stretched(piece, frame, [*radius; 2], by)?,
        geom::Curve::Ellipse { frame, major, minor } => stretched(piece, frame, [*major, *minor], by)?,
    })
}

fn stretched(piece: &Segment, frame: &Frame, radii: [f64; 2], by: &Matrix) -> Result<Segment> {
    if frame.z.x != 0.0 || frame.z.y != 0.0 {
        return Err(Error::missing("stretching a curve that leaves the plane of the sketch", "sketch"));
    }
    let (x, y) = (by.vector(frame.x * radii[0]), by.vector(frame.y * radii[1]));
    let (major, minor) = axes(x, y);
    // The new parameter differs from the old one by a fixed angle, once both run the same way round.
    let normal = Vec3::Z * x.cross(y).z.signum();
    let frame =
        Frame::new(by.point(frame.origin), normal, major).ok_or_else(|| Error::broken("an ellipse has no axis"))?;
    let curve = geom::Curve::Ellipse { frame, major: major.length(), minor };
    let start = curve.nearest(by.point(piece.start_point()));
    Ok(Segment { curve, start, end: start + piece.end - piece.start })
}

pub(super) fn renumber(kind: &mut CurveKind, new: impl Fn(u32) -> u32) {
    let change = |point: &mut u32| *point = new(*point);
    match kind {
        CurveKind::Line { start, end } | CurveKind::Exact { start, end, .. } => {
            [start, end].into_iter().for_each(change)
        }
        CurveKind::Circle { centre, .. } => change(centre),
        CurveKind::Arc { centre, start, end } => [centre, start, end].into_iter().for_each(change),
        CurveKind::Ellipse { centre, ends, .. } => {
            change(centre);
            ends.iter_mut().flatten().for_each(change);
        }
        CurveKind::Fitted { points, .. } | CurveKind::Control { points, .. } => points.iter_mut().for_each(change),
        CurveKind::Gone => {}
    }
}
