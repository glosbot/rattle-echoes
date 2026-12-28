// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Extrusions whose sides lean: where the points of the outline go, and the surfaces behind lines and arcs.

use crate::Extrude;
use crate::outline::{Outline, SAME, Side};
use area2d::triangulate;
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::FRAC_PI_2;

/// An extrusion in one or two parts, from below.
pub(crate) struct Parts {
    /// Heights, and how far the sides have moved outwards there.
    pub levels: Vec<(f64, f64)>,
    /// One for each part between two levels.
    pub tapers: Vec<f64>,
    /// The height where the body has the size of the outlines.
    pub own: f64,
}

pub(crate) fn parts(step: &Extrude, low: f64, high: f64) -> Result<Parts> {
    if step.taper.iter().any(|angle| angle.is_nan() || angle.abs() >= FRAC_PI_2) {
        return Err(Error::refused(format!("sides cannot lean by {:?} radians", step.taper)));
    }
    if step.taper == [0.0, 0.0] {
        return Ok(Parts { levels: vec![(low, 0.0), (high, 0.0)], tapers: vec![0.0], own: low });
    }
    let own = if low - SAME < 0.0 && 0.0 < high + SAME { 0.0 } else { step.start };
    let [down, up] = if step.start < step.end { step.taper } else { [step.taper[1], step.taper[0]] };
    let mut parts = Parts { levels: vec![(own, 0.0)], tapers: Vec::new(), own };
    if own - low > SAME {
        parts.levels.insert(0, (low, (own - low) * down.tan()));
        parts.tapers.push(down);
    }
    if high - own > SAME {
        parts.levels.push((high, (high - own) * up.tan()));
        parts.tapers.push(up);
    }
    Ok(parts)
}

/// The points of an outline at its end, and the triangles between them.
type Grown = (Vec<Vec2>, Vec<[u32; 3]>);

/// The points of an outline whose sides have all moved outwards by `by` millimetres, with the numbers they had, and
/// the triangles between them. `None` when that is not enough: a corner beside an arc does not go straight, a side has
/// become too short, or sides have met.
pub(crate) fn grown(outline: &Outline, by: f64) -> Result<Option<Grown>> {
    let mut points = outline.points.clone();
    if by == 0.0 {
        return Ok(Some((points, outline.triangles.clone())));
    }
    for side in &outline.sides {
        let last = side.points.len() - 1;
        for point in &side.points[1..last] {
            let p = outline.points[*point as usize];
            points[*point as usize] = p + outwards(&side.piece, p)? * by;
        }
        let corner = side.points[last] as usize;
        let Some(step) = step(&side.piece, &outline.sides[side.next].piece, outline.points[corner], by)? else {
            return Ok(None);
        };
        points[corner] = outline.points[corner] + step * by;
    }
    if outline.sides.iter().any(|side| vanished(side, &points, by)) {
        return Ok(None);
    }
    let filled = triangulate(&points, &outline.rings())?;
    Ok((filled.fault <= SAME).then_some((points, filled.triangles)))
}

/// How far the corner between a piece and the next one goes for each millimetre that both move outwards, up to `by`
/// millimetres. Every side stays parallel to itself, and no arc is put around the corner, also where it is very sharp.
/// `None` where its way is not straight, beside an arc.
fn step(piece: &Segment, next: &Segment, from: Vec2, by: f64) -> Result<Option<Vec2>> {
    let (a, b) = (outwards(piece, from)?, outwards(next, from)?);
    // Two pieces that go on in the same direction, as far as `by` lets one see it
    if a.dot(b) > 0.0 && (a.cross(b) * by).abs() < SAME {
        return Ok(Some(a));
    }
    let is_line = |piece: &Segment| matches!(piece.curve, Curve::Line { .. });
    if !(is_line(piece) && is_line(next)) {
        return Ok(None);
    }
    if a.dot(b) > -0.999 {
        return Ok(Some((a + b) / (1.0 + a.dot(b))));
    }
    if a.cross(b) == 0.0 {
        return Err(Error::refused("a side of the outline runs back along the one before"));
    }
    // The same place, without the difference of two numbers that are nearly equal
    Ok(Some(a + Vec2::new(-a.y, a.x) * ((1.0 - a.dot(b)) / a.cross(b))))
}

/// 1 where the area lies inside an arc, -1 where it lies around it.
fn turn(arc: &Segment) -> f64 {
    match &arc.curve {
        Curve::Circle { frame, .. } => (frame.z.z * (arc.end - arc.start)).signum(),
        _ => 0.0,
    }
}

/// The direction that leads out of the area at a point of a piece, with length 1.
fn outwards(piece: &Segment, p: Vec2) -> Result<Vec2> {
    let way = match &piece.curve {
        Curve::Line { direction, .. } => {
            Some(Vec2::new(direction.y, -direction.x) * (piece.end - piece.start).signum())
        }
        Curve::Circle { frame, .. } => (p - Vec2::new(frame.origin.x, frame.origin.y)).unit().map(|v| v * turn(piece)),
        _ => None,
    };
    way.ok_or_else(|| Error::broken("a side of an extrusion without a way out"))
}

/// How many times as large the largest arc becomes when the sides move outwards by `by` millimetres.
pub(crate) fn widest(borders: &[sketch::Border], by: f64) -> f64 {
    let factor = |piece: &Segment| match &piece.curve {
        Curve::Circle { radius, .. } => (radius + turn(piece) * by) / radius,
        _ => 1.0,
    };
    borders.iter().flatten().map(|(_, piece)| factor(piece)).fold(1.0, f64::max)
}

/// The surface that a piece of an outline leaves behind when it leans outwards by `angle` on its way up, or on its way
/// down. `place` is the plane where the outline has its own size.
pub(crate) fn leaning(place: &Frame, piece: &Segment, angle: f64, up: bool) -> Result<Surface> {
    let angle = if up { angle } else { -angle };
    match &piece.curve {
        Curve::Line { origin, direction } => {
            let (right, sign) = (direction.cross(Vec3::Z), (piece.end - piece.start).signum());
            let across = place.vector(right * angle.cos() - Vec3::Z * (sign * angle.sin()));
            let frame = Frame::new(place.point(*origin), across, place.vector(*direction));
            Ok(Surface::Plane { frame: frame.ok_or_else(|| Error::refused("a line of the outline has no direction"))? })
        }
        Curve::Circle { frame, radius } => {
            let frame = Frame { origin: place.point(frame.origin), ..*place };
            Ok(Surface::Cone { frame, radius: *radius, half_angle: angle * turn(piece) })
        }
        _ => Err(Error::broken("a curve that leans by itself")),
    }
}

fn vanished(side: &Side, points: &[Vec2], by: f64) -> bool {
    match &side.piece.curve {
        Curve::Line { direction, .. } => {
            let [a, b] = [side.points[0], side.points[side.points.len() - 1]].map(|i| points[i as usize]);
            let along = Vec2::new(direction.x, direction.y) * (side.piece.end - side.piece.start).signum();
            (b - a).dot(along) < SAME
        }
        Curve::Circle { radius, .. } => radius + turn(&side.piece) * by < SAME,
        _ => false,
    }
}
