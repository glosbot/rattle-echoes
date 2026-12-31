// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The convolution of two borders: every piece of one, moved by the places of the other that have the same outward
//! normal. It goes around each point of the sum of the two areas at least once and around no other (Guibas, Ramshaw,
//! Stolfi, "A kinetic framework for computational geometry", 1983; Wein, "Exact and efficient construction of planar
//! Minkowski sums using the convolution method", 2006). Here a direction where a border turns inwards runs backwards,
//! and the pieces that go with it count the other way.

use super::walk::{SAME_WAY, Step, parameter, way, wrap};
use crate::flat::flat;
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Matrix, Result, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// How far a fitted sum of two curves may lie from the true one, in millimetres.
const FIT: f64 = 1e-7;

/// A directed piece of the convolution.
pub type Piece = (u32, Segment);

/// The interval that a turn covers: its lower end and its length.
fn interval(from: f64, turn: f64) -> (f64, f64) {
    if turn >= 0.0 { (from, turn) } else { (from + turn, -turn) }
}

/// Is `angle` in [low, low + length), or in (low, low + length] when `after`?
fn holds(angle: f64, (low, length): (f64, f64), after: bool) -> bool {
    let mut d = (angle - low).rem_euclid(TAU);
    if d > TAU - SAME_WAY {
        d = 0.0;
    }
    if after { d > SAME_WAY && d <= length + SAME_WAY } else { d < length - SAME_WAY }
}

/// The common parts of two intervals of angles, as intervals.
fn overlaps((a, la): (f64, f64), (b, lb): (f64, f64)) -> Vec<(f64, f64)> {
    let a = a.rem_euclid(TAU);
    let b = b.rem_euclid(TAU);
    let mut found = Vec::new();
    for k in [-1.0, 0.0, 1.0] {
        let low = a.max(b + k * TAU);
        let high = (a + la).min(b + lb + k * TAU);
        if high - low > SAME_WAY {
            found.push((low, high - low));
        }
    }
    found
}

/// All pieces of the convolution of two walks.
pub fn convolve(one: &[Step], other: &[Step]) -> Result<Vec<Piece>> {
    let mut found = Vec::new();
    for a in one {
        for b in other {
            match (a, b) {
                (Step::Corner { .. }, Step::Corner { .. }) => {}
                // A piece of one border moved to a corner of the other. Its lines are taken at an angle of the corner
                // that starts it for the first border and ends it for the second, which settles parallel sides.
                (Step::Corner { at, from, turn }, Step::Edge { number, segment, from: f, turn: t }) => {
                    moved_by(*number, segment, (*f, *t), *at, (*from, *turn), false, &mut found)?;
                }
                (Step::Edge { number, segment, from: f, turn: t }, Step::Corner { at, from, turn }) => {
                    moved_by(*number, segment, (*f, *t), *at, (*from, *turn), true, &mut found)?;
                }
                (
                    Step::Edge { number, segment, from, turn },
                    Step::Edge { number: n2, segment: s2, from: f2, turn: t2 },
                ) => match (*turn == 0.0, *t2 == 0.0) {
                    (true, true) => {}
                    // A line moved by the place of the curve with its direction.
                    (true, false) => {
                        if holds(*from, interval(*f2, *t2), true) {
                            let place = flat(s2.curve.point(parameter(s2, *f2, *t2, *from)?));
                            push(*number, segment.clone(), place, t2.signum(), &mut found)?;
                        }
                    }
                    (false, true) => {
                        if holds(*f2, interval(*from, *turn), false) {
                            let place = flat(segment.curve.point(parameter(segment, *from, *turn, *f2)?));
                            push(*n2, s2.clone(), place, turn.signum(), &mut found)?;
                        }
                    }
                    (false, false) => {
                        for range in overlaps(interval(*from, *turn), interval(*f2, *t2)) {
                            sum(*number, (segment, *from, *turn), (s2, *f2, *t2), range, &mut found)?;
                        }
                    }
                },
            }
        }
    }
    Ok(found)
}

/// The piece of an edge that goes with a corner of the other border.
fn moved_by(
    number: u32,
    segment: &Segment,
    (from, turn): (f64, f64),
    at: Vec2,
    (corner_from, corner_turn): (f64, f64),
    after: bool,
    found: &mut Vec<Piece>,
) -> Result<()> {
    let sense = corner_turn.signum();
    let corner = interval(corner_from, corner_turn);
    if turn == 0.0 {
        if holds(from, corner, after) {
            push(number, segment.clone(), at, sense, found)?;
        }
        return Ok(());
    }
    for (low, length) in overlaps(interval(from, turn), corner) {
        let a = parameter(segment, from, turn, low)?;
        let b = parameter(segment, from, turn, low + length)?;
        // In the direction of the edge.
        let (start, end) = if turn > 0.0 { (a, b) } else { (b, a) };
        push(number, Segment { curve: segment.curve.clone(), start, end }, at, sense, found)?;
    }
    Ok(())
}

/// Moves a piece and turns it round when `sense` is below 0.
fn push(number: u32, segment: Segment, by: Vec2, sense: f64, found: &mut Vec<Piece>) -> Result<()> {
    let matrix = Matrix { x: Vec3::X, y: Vec3::Y, z: Vec3::Z, origin: Vec3::new(by.x, by.y, 0.0) };
    let moved = segment.moved(&matrix).ok_or_else(|| Error::broken("a curve of a Minkowski sum could not be moved"))?;
    found.push((number, if sense < 0.0 { moved.reversed() } else { moved }));
    Ok(())
}

/// The sum of two curved edges over the directions that both have.
fn sum(
    number: u32,
    (a, a_from, a_turn): (&Segment, f64, f64),
    (b, b_from, b_turn): (&Segment, f64, f64),
    (low, length): (f64, f64),
    found: &mut Vec<Piece>,
) -> Result<()> {
    let sense = a_turn.signum() * b_turn.signum();
    let piece = match (&a.curve, &b.curve) {
        (Curve::Circle { frame: f, radius: r }, Curve::Circle { frame: g, radius: s }) => {
            // The point with the outward normal n lies at centre + r n on a convex arc and centre - r n on a concave
            // one.
            let radius = a_turn.signum() * r + b_turn.signum() * s;
            if radius.abs() <= 1e-9 {
                return Ok(());
            }
            let turned = if radius < 0.0 { PI } else { 0.0 };
            let start = wrap(low - FRAC_PI_2 + turned);
            let centre = f.origin + g.origin;
            let frame = Frame::new(centre, Vec3::Z, Vec3::X).ok_or_else(|| Error::broken("no frame"))?;
            let curve = Curve::Circle { frame, radius: radius.abs() };
            Segment { curve, start, end: start + length }
        }
        _ => fitted((a, a_from, a_turn), (b, b_from, b_turn), (low, length))?,
    };
    found.push((number, if sense < 0.0 { piece.reversed() } else { piece }));
    Ok(())
}

/// How fast the direction turns with the parameter, per unit of length of the parameter's way.
fn turning(segment: &Segment, t: f64) -> f64 {
    let [_, v, a] = segment.curve.derivatives(t).map(flat);
    (v.cross(a) / v.dot(v)).abs() * (segment.end - segment.start).abs()
}

/// A spline along the sum of two curves over the directions from `low` on, in rising direction.
fn fitted(one: (&Segment, f64, f64), other: (&Segment, f64, f64), (low, length): (f64, f64)) -> Result<Segment> {
    // The curve that drives the parameter is one whose direction stands still nowhere, or at an end of which the
    // other one does.
    let ends = |(s, from, turn): (&Segment, f64, f64)| -> Result<(f64, f64, f64)> {
        let a = parameter(s, from, turn, low)?;
        let b = parameter(s, from, turn, low + length)?;
        Ok((a, b, turning(s, a).min(turning(s, b))))
    };
    let (first, second) = (ends(one)?, ends(other)?);
    let (driver, follower, (a, b, slow), rest) =
        if first.2 <= second.2 { (one, other, first, second.2) } else { (other, one, second, first.2) };
    if slow < 1e-6 && rest < 1e-6 {
        return Err(Error::limit("a Minkowski sum of two curves that are both flat at the same direction"));
    }
    let (d, _, _) = driver;
    let (f, f_from, f_turn) = follower;
    // In rising direction.
    let place = |u: f64| -> Result<Vec3> {
        let t = a + (b - a) * u.clamp(0.0, 1.0);
        let at = |end: f64| {
            if u <= 0.0 {
                a
            } else if u >= 1.0 {
                b
            } else {
                end
            }
        };
        let t = at(t);
        let angle = way(d, t.clamp(d.start.min(d.end), d.start.max(d.end)))?;
        let s = parameter(f, f_from, f_turn, angle)?;
        Ok(d.curve.point(t) + f.curve.point(s))
    };
    let spline = Spline::along(1.0, &[], FIT, &place)?;
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 })
}
