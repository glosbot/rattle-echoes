// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Two curves become one.

use super::piece::{Run, turned_after};
use crate::plane::TOUCH;
use crate::solver::Entity;
use crate::{CurveKind, Drawing};
use geom::{Curve, Segment, Spline};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// Two round curves are one when their centres, radii and axes differ by less than this, in millimetres.
const SAME: f64 = 1e-7;
/// Curves whose directions differ by more than this, as the sine of the angle, meet at a corner: 0.01 degrees.
const CORNER: f64 = 2e-4;

/// Joins a curve with another one that goes on from one of its ends, and gives what went: the second curve and the points
/// that nothing needs any more. The first one keeps its number.
///
/// Pieces of one line, one circle, one ellipse become a longer piece of it, or the whole when they close it. All others
/// become one exact spline that runs as both did; it can bend differently on both sides of the place where they met.
///
/// Refused: curves that do not meet in an end, that meet at a corner, a closed or a reference curve.
pub fn join(drawing: &mut Drawing, curve: u32, other: u32) -> Result<Vec<Entity>> {
    if curve == other {
        return Err(Error::refused("a curve cannot be joined with itself"));
    }
    let (one, two) = (Run::to_change(drawing, curve)?, Run::to_change(drawing, other)?);
    let (Some(own), Some(others)) = (one.ends.filter(|_| !one.closed), two.ends.filter(|_| !two.closed)) else {
        return Err(Error::refused("a curve that goes around has no end to be joined"));
    };
    let ends = |run: &Run| [run.segment.start_point(), run.segment.end_point()];
    let (a, b) = (ends(&one), ends(&two));
    let meet = |i: usize, k: usize| (a[i] - b[k]).length() <= TOUCH;
    let Some((i, k)) = [(1, 0), (0, 1), (1, 1), (0, 0)].into_iter().find(|&(i, k)| meet(i, k)) else {
        return Err(Error::refused("the two curves do not meet in their ends"));
    };
    let mut two_way = two.segment.clone();
    if i == k {
        two_way = turned(&two_way);
    }
    let (first, second) = if i == 1 { (one.segment.clone(), two_way) } else { (two_way, one.segment.clone()) };
    let corner = match (first.curve.tangent(first.end), second.curve.tangent(second.start)) {
        (Some(a), Some(b)) => a.dot(b) < 0.0 || a.cross(b).length() > CORNER,
        _ => true,
    };
    if corner {
        return Err(Error::refused("the two curves meet at a corner"));
    }
    // The points at the far ends, in walking order.
    let far = if i == 1 { [own[0], others[1 - k]] } else { [others[1 - k], own[1]] };
    let mut gone = Vec::new();
    if let (Curve::Line { .. }, Curve::Line { .. }) = (&one.segment.curve, &two.segment.curve) {
        drawing.become_kind(curve, CurveKind::Line { start: far[0], end: far[1] }, &mut gone);
        gone.extend(drawing.erase(Entity::Curve(other as usize), &[])?);
        return Ok(gone);
    }
    match one_piece(&one.segment, &two.segment) {
        Some((segment, own_first)) => {
            // A round curve always runs with its parameter, whichever way the second one lay.
            let ends = if own_first { [own[0], others[1]] } else { [others[0], own[1]] };
            // Both ends are met: the two make the whole.
            let ends = if meet(1, 0) && meet(0, 1) { [ends[0]; 2] } else { ends };
            drawing.reshape(curve, segment, ends, &mut gone);
        }
        None => {
            let segment = seamless(&first, &second)?;
            let closes = (segment.start_point() - segment.end_point()).length() <= TOUCH;
            let ends = if closes { [far[0]; 2] } else { far };
            let kind = CurveKind::Exact { curve: segment, start: ends[0], end: ends[1] };
            drawing.become_kind(curve, kind, &mut gone);
        }
    }
    gone.extend(drawing.erase(Entity::Curve(other as usize), &[])?);
    Ok(gone)
}

/// The same way back, with a rising parameter: a spline that is turned around.
fn turned(segment: &Segment) -> Segment {
    let spline = segment.to_spline().reversed();
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// Both pieces as one piece of the curve on which they lie, and whether the first one comes first on it.
fn one_piece(one: &Segment, two: &Segment) -> Option<(Segment, bool)> {
    let near = |a: Vec3, b: Vec3| (a - b).length() <= SAME;
    match (&one.curve, &two.curve) {
        (Curve::Circle { frame, radius }, Curve::Circle { frame: other, radius: size }) => {
            let same = near(frame.origin, other.origin) && (radius - size).abs() <= SAME && frame.z.dot(other.z) > 0.0;
            same.then(|| round(one, two))
        }
        (Curve::Ellipse { frame, major, minor }, Curve::Ellipse { frame: other, major: long, minor: short }) => {
            let same = near(frame.origin, other.origin)
                && (major - long).abs() <= SAME
                && (minor - short).abs() <= SAME
                && near(frame.x * *major, other.x * *long)
                && frame.z.dot(other.z) > 0.0;
            same.then(|| round(one, two))
        }
        _ => None,
    }
}

/// Two pieces of one round curve that touch in an end.
fn round(one: &Segment, two: &Segment) -> (Segment, bool) {
    let after = (one.end_point() - two.start_point()).length() <= TOUCH;
    let (first, second) = if after { (one, two) } else { (two, one) };
    let from = first.curve.nearest(second.start_point());
    let begins = turned_after(&first.curve, from, first.start);
    let end = begins + (second.end - second.start);
    (Segment { curve: first.curve.clone(), start: first.start, end }, after)
}

/// One spline that runs along one piece and then along the next, which begins where the first one ends. Its parameter is
/// that of the first piece, and goes on with the same speed on the second.
pub(super) fn seamless(first: &Segment, second: &Segment) -> Result<Segment> {
    let (one, two) = (first.to_spline(), second.to_spline());
    let degree = one.degree.max(two.degree);
    let (one, two) = (one.raised(degree), two.raised(degree));
    let ((start, joint), (from, to)) = (one.domain(), two.domain());
    let (before, behind) = (one.derivatives(joint)[1].length(), two.derivatives(from)[1].length());
    let scale = if before > 0.0 && behind > 0.0 { behind / before } else { 1.0 };
    let weight = |spline: &Spline, i: usize| if spline.weights.is_empty() { 1.0 } else { spline.weights[i] };
    let last = one.points.len() - 1;
    let factor = weight(&one, last) / weight(&two, 0);
    let mut knots = one.knots[..one.knots.len() - 1].to_vec();
    knots.extend(two.knots[degree + 1..].iter().map(|knot| joint + (knot - from) * scale));
    let mut points = one.points.clone();
    points.extend_from_slice(&two.points[1..]);
    let mut weights = Vec::new();
    if !(one.weights.is_empty() && two.weights.is_empty()) {
        weights.extend((0..=last).map(|i| weight(&one, i)));
        weights.extend((1..two.points.len()).map(|i| weight(&two, i) * factor));
    }
    let spline = Spline { degree, knots, points, weights };
    spline.check().map_err(Error::broken)?;
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end: joint + (to - from) * scale })
}
