// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves thrown onto the faces of a body: in one direction, from a point, square to the faces, to the nearest place, or
//! wrapped around.

mod nearest;
mod square;
mod strip;
mod wrap;

pub use wrap::wrap_on;

use crate::checks::{in_reach, near};
use body::{Body, Crossings, Look, Piece, Shapes, Topology, Trimmed, together};
use geom::{Curve, Segment};
use num::{Error, Result, Vec3};

/// Two places this close together are one, in millimetres.
const ONE: f64 = 1e-6;

/// A jump on a face is longer than this, in millimetres.
const JUMP: f64 = 1e-3;
/// So many pieces of a curve are looked at to find a jump.
const STEPS: usize = 64;

/// How a curve goes to a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Throw {
    /// Along a direction and against it, onto all faces that are met. The direction need not have length 1.
    Along(Vec3),
    /// On the rays from a point through the curve and on behind it, onto all faces that are met.
    From(Vec3),
    /// Square to the faces: a place of a face belongs to the answer when the curve goes through the line on which its
    /// normal lies. Around a cylinder, a cone, a ball and a ring that is so on the near side and on the far one. On a
    /// spline surface only places count that are nearer to the curve than their surroundings.
    Square,
    /// Each place of the curve goes to the nearest place of all faces. That can lie on an edge, and in a corner a whole
    /// piece of the curve can come together. Where the nearest place jumps from one face to another, the answer has a gap.
    Nearest,
}

/// Throws curves onto the faces of a body, or onto those with the given numbers of `Topology::faces`.
///
/// The answer holds the curves on the faces, each piece with the numbers of its faces in `Piece::faces`, and the single
/// points on which a curve comes together or that it only touches. Where nothing is met it is empty. With [`Throw::Along`]
/// and [`Throw::From`] the wires come in the order in which they are met, those against the direction first.
///
/// Lines, circles and ellipses are exact where the answer is one, and so is every curve that falls onto a plane. All others
/// are splines of degree 3 at most 1e-6 mm beside the true curve.
///
/// Refused: a direction without length, a point on the body, a curve without length, and a curve that runs into the axis of
/// a round face so that no place on it is square to it or nearest; the text says which.
pub fn project_on(
    shapes: &Shapes,
    (body, topology): (&Body, &Topology),
    faces: Option<&[u32]>,
    curves: &[Segment],
    how: Throw,
) -> Result<Crossings> {
    let eye = match how {
        Throw::Along(way) | Throw::From(way) => near(way),
        Throw::Square | Throw::Nearest => true,
    };
    if !(eye && curves.iter().all(in_reach)) {
        return Err(Error::argument("project_on: a curve, a point or a direction is not finite or beyond 1e9 mm"));
    }
    let trimmed = Trimmed::new(shapes, body, topology, faces)?;
    let (mut pieces, mut points) = (Vec::new(), Vec::new());
    for curve in curves {
        for curve in smooth(curve)? {
            let (own, more) = match how {
                Throw::Along(way) => strip::thrown(&trimmed, body, &curve, Look::Along(way))?,
                Throw::From(eye) => strip::thrown(&trimmed, body, &curve, Look::From(eye))?,
                Throw::Square => square::thrown(&trimmed, &curve)?,
                Throw::Nearest => nearest::thrown(shapes, (body, topology), &trimmed, &curve)?,
            };
            pieces.extend(own);
            points.extend(more);
        }
    }
    let mut found = together(pieces, points);
    let far = |p: Vec3| match how {
        Throw::Along(way) => p.dot(way),
        Throw::From(eye) => (p - eye).length(),
        _ => 0.0,
    };
    // By the middle of the first piece
    let place = |piece: &Piece| piece.curve.curve.point((piece.curve.start + piece.curve.end) / 2.0);
    found.wires.sort_by(|a, b| far(place(&a.pieces[0])).total_cmp(&far(place(&b.pieces[0]))));
    found.points.sort_by(|a, b| far(*a).total_cmp(&far(*b)));
    Ok(found)
}

/// The pieces of a curve between its kinks.
fn smooth(curve: &Segment) -> Result<Vec<Segment>> {
    let is_number = [curve.start, curve.end].iter().all(|t| t.is_finite());
    if !is_number || curve.start == curve.end || !(curve.length() > ONE) {
        return Err(Error::refused("a curve without length cannot be thrown onto a body"));
    }
    let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
    let mut stops = vec![low];
    if let Curve::Spline(spline) = &curve.curve {
        for (i, &knot) in spline.knots.iter().enumerate() {
            let times = spline.knots[i..].iter().take_while(|&&other| other == knot).count();
            let is_new = i == 0 || spline.knots[i - 1] != knot;
            if is_new && times >= spline.degree && knot > low && knot < high && is_kink(curve, knot, high - low) {
                stops.push(knot);
            }
        }
    }
    stops.push(high);
    let part = |pair: &[f64]| Segment { curve: curve.curve.clone(), start: pair[0], end: pair[1] };
    let mut parts: Vec<Segment> = stops.windows(2).map(part).collect();
    if curve.start > curve.end {
        parts = parts.iter().rev().map(Segment::reversed).collect();
    }
    Ok(parts)
}

/// Whether the direction jumps at a parameter.
fn is_kink(curve: &Segment, t: f64, range: f64) -> bool {
    let beside = [-1e-9, 1e-9].map(|by| curve.curve.tangent(t + by * range));
    let [Some(a), Some(b)] = beside else { return true };
    (a - b).length() > 1e-6
}

/// Whether a function of a parameter stays in one place, seen at several values.
fn stands(at: &dyn Fn(f64) -> Option<Vec3>, start: f64, end: f64) -> Option<Vec3> {
    let first = at(start)?;
    let is_there =
        |i: i32| at(start + (end - start) * f64::from(i) / 16.0).is_some_and(|p| (p - first).length() <= ONE);
    (1..=16).all(is_there).then_some(first)
}

/// The stretches between two parameters on which a place on a face goes on without a jump. It jumps where the curve goes
/// through the axis of a round face, for example: there the other side becomes the nearest one.
fn unbroken(at: &dyn Fn(f64) -> Option<Vec3>, curve: &Segment, start: f64, end: f64) -> Vec<[f64; 2]> {
    let part = |i: usize| start + (end - start) * i as f64 / STEPS as f64;
    // Beside a jump the way to the axis needs a length to have a direction
    let speed = curve.curve.derivatives((start + end) / 2.0)[1].length();
    let room = ONE / 2.0 / speed.max(ONE) * (end - start).signum();
    let mut jumps = Vec::new();
    for i in 0..STEPS {
        let (mut a, mut b) = (part(i), part(i + 1));
        let (mut from, mut to) = (at(a), at(b));
        while let (Some(p), Some(q)) = (from, to) {
            let far = (p - q).length();
            if far <= JUMP {
                break;
            }
            let half = (a + b) / 2.0;
            if half == a || half == b {
                jumps.push(half);
                break;
            }
            let middle = at(half);
            if middle.is_none_or(|middle| (middle - p).length() > (middle - q).length()) {
                (b, to) = (half, middle);
            } else {
                (a, from) = (half, middle);
            }
        }
        jumps.extend(from.is_none().then_some(a));
        jumps.extend(to.is_none().then_some(b));
    }
    jumps.dedup();
    let mut stretches = Vec::new();
    let mut first = start;
    for jump in jumps {
        stretches.push([first, jump - room]);
        first = jump + room;
    }
    stretches.push([first, end]);
    stretches.retain(|[a, b]| (b - a) * room > room * room * 2.0 && at((a + b) / 2.0).is_some());
    stretches
}

fn unfollowed(p: Vec3) -> Error {
    let Vec3 { x, y, z } = p;
    Error::refused(format!("a curve on a face cannot be followed beside ({x:.4}, {y:.4}, {z:.4})"))
}
