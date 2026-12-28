// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves beside ellipses and splines, and the walls that lean over them.
//!
//! A curve at a fixed distance from an ellipse or a spline is no spline itself. Here it becomes one of degree 5 that has
//! the place, the direction and the bending of the true curve at every knot, with so many knots that it stays within
//! `CLOSE`. The curve below and the one above get the same knots and the same parameters, so the straight ways between
//! them are the ways on which the points of the side move, and the wall has the same slope everywhere.

use super::side::{Side, flat, right};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::sync::Arc;

/// How far the splines may lie from the true curves, in millimetres. A hundredth of what counts as one place.
const CLOSE: f64 = 1e-8;
const DEGREE: usize = 5;
/// More steps than this are not needed by any curve that a sketch can hold.
const MOST: usize = 4096;

/// The points of the splines at two heights, for one list of knots.
struct Rows {
    knots: Vec<f64>,
    rows: [Vec<Vec2>; 2],
}

/// The place and the first two derivatives of the side at a height. The second one is taken towards the inside of a
/// step, because the third derivative of a spline may jump at a knot.
fn bent(side: &Side, u: f64, inside: f64, h: f64) -> [Vec2; 3] {
    let by = side.speed * h;
    let first = |u: f64| -> Vec2 {
        let [_, first, second] = side.own(u);
        first * (1.0 + first.cross(second) / first.length().powi(3) * by)
    };
    let [p, way, second] = side.own(u);
    if by == 0.0 {
        // At a knot of low degree the second derivative belongs to one of its sides
        let near = side.own(u + inside)[2];
        return [p, way, if (near - second).length() > 1e-3 * second.length() { near } else { second }];
    }
    let place = p + right(way).unit().unwrap_or(Vec2::ZERO) * by;
    // From one side, right to the third power of the step
    let [a, b, c, d] = [1e-6, 1.0, 2.0, 3.0].map(|k| first(u + inside * k));
    [place, a, (a * -11.0 + b * 18.0 - c * 9.0 + d * 2.0) / (6.0 * inside)]
}

/// The six points of the spline piece with these ends.
fn hermite(a: [Vec2; 3], b: [Vec2; 3], step: f64) -> [Vec2; 6] {
    let (one, two) = (step / 5.0, step * step / 20.0);
    [
        a[0],
        a[0] + a[1] * one,
        a[0] + a[1] * (2.0 * one) + a[2] * two,
        b[0] - b[1] * (2.0 * one) + b[2] * two,
        b[0] - b[1] * one,
        b[0],
    ]
}

fn inside(points: &[Vec2; 6], t: f64) -> Vec2 {
    let mut row = *points;
    for left in (1..6).rev() {
        for i in 0..left {
            row[i] = row[i] * (1.0 - t) + row[i + 1] * t;
        }
    }
    row[0]
}

fn rows(side: &Side, [low, high]: [f64; 2], heights: [f64; 2]) -> Result<Rows> {
    let mut breaks = vec![low, high];
    if let Curve::Spline(spline) = &side.curve {
        breaks.extend(spline.knots.iter().map(|knot| knot * side.sense));
    } else {
        breaks.extend((1..8).map(|i| low + (high - low) * f64::from(i) / 8.0));
    }
    breaks.retain(|u| (low..=high).contains(u));
    breaks.sort_unstable_by(f64::total_cmp);
    let least = 1e-9 * (high - low);
    breaks.dedup_by(|b, a| *b - *a < least);
    let last = breaks.len() - 1;
    breaks[last] = high;

    let mut waiting: Vec<[f64; 2]> = breaks.windows(2).rev().map(|ends| [ends[0], ends[1]]).collect();
    let mut knots = vec![low; DEGREE + 1];
    let mut rows = [Vec::new(), Vec::new()];
    let (mut count, mut ways) = (0, [Vec2::ZERO; 2]);
    let far = side.own(low)[0].length().max(side.own(high)[0].length());
    while let Some([a, b]) = waiting.pop() {
        let step = b - a;
        let ends = heights.map(|h| [bent(side, a, step * 1e-4, h), bent(side, b, step * -1e-4, h)]);
        let pieces = ends.map(|[a, b]| hermite(a, b, step));
        let off = |row: usize| {
            let place = |t: f64| (inside(&pieces[row], t) - side.at(a + step * t, heights[row])).length();
            [0.2, 0.35, 0.5, 0.65, 0.8].map(place).into_iter().fold(0.0, f64::max)
        };
        let worst = off(0).max(off(1));
        if !worst.is_finite() {
            return Err(Error::refused("a curve of the outline stands still, so it has no side"));
        }
        if worst > CLOSE.max(1e-14 * far) && step > least {
            waiting.extend([[(a + b) / 2.0, b], [a, (a + b) / 2.0]]);
            continue;
        }
        count += 1;
        if count > MOST {
            return Err(Error::refused("a curve of the outline bends too often for a wall that leans"));
        }
        // Where place and direction go on at the knot, the point in between is not needed. Beside a curve whose bending
        // jumps only the direction goes on, not how fast the spline runs.
        let even = (0..2).all(|k| (ends[k][0][1] - ways[k]).length() <= 1e-7 * ways[k].length());
        for (row, piece) in rows.iter_mut().zip(&pieces) {
            if count > 1 && even {
                row.pop();
            }
            row.extend_from_slice(&piece[usize::from(count > 1)..]);
        }
        if count > 1 {
            knots.extend(std::iter::repeat_n(a, if even { DEGREE - 1 } else { DEGREE }));
        }
        ways = ends.map(|ends| ends[1][1]);
    }
    knots.extend([high; DEGREE + 1]);
    Ok(Rows { knots, rows })
}

/// The side at a height, as a spline that is walked from `low` to `high`.
pub(crate) fn beside(side: &Side, span: [f64; 2], h: f64) -> Result<Segment> {
    let Rows { knots, rows: [row, _] } = rows(side, span, [h, h])?;
    let points = row.into_iter().map(|p| Vec3::new(p.x, p.y, 0.0)).collect();
    let spline = Spline { degree: DEGREE, knots, points, weights: Vec::new() };
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start: span[0], end: span[1] })
}

/// The wall above a side from its own height to `height`, in the plane `place` whose z points where the wall goes.
/// `shift` is how far the whole outline moves aside for each millimetre.
pub(crate) fn wall(side: &Side, span: [f64; 2], height: f64, place: &Frame, shift: Vec2, up: f64) -> Result<Surface> {
    let Rows { knots, rows: [low, high] } = rows(side, span, [0.0, height])?;
    let put = |p: Vec2, h: f64| place.point(Vec3::new(p.x + shift.x * h, p.y + shift.y * h, h * up));
    let points = low.iter().zip(&high).flat_map(|(a, b)| [put(*a, 0.0), put(*b, height)]).collect();
    let knots_v = vec![0.0, 0.0, 1.0, 1.0];
    Ok(Surface::Spline(Arc::new(SplineSurface {
        degree_u: DEGREE,
        degree_v: 1,
        knots_u: knots,
        knots_v,
        points,
        weights: Vec::new(),
    })))
}

/// The places inside a piece where its curve has a kink, as parameters of the curve.
pub(crate) fn kinks(piece: &Segment) -> Vec<f64> {
    let Curve::Spline(spline) = &piece.curve else { return Vec::new() };
    let (low, high) = (piece.start.min(piece.end), piece.start.max(piece.end));
    let mut found: Vec<f64> = Vec::new();
    for ends in spline.knots.windows(spline.degree.max(1)) {
        let knot = ends[0];
        let is_new = found.last().is_none_or(|last| *last < knot);
        if knot == ends[ends.len() - 1] && low < knot && knot < high && is_new {
            // Many programs write a smooth curve with such knots, too
            let near = (high - low) * 1e-7;
            let [before, behind] = [knot - near, knot + near].map(|t| flat(spline.derivatives(t)[1]));
            let turn = before.cross(behind).atan2(before.dot(behind)).abs();
            if turn > 1e-5 {
                found.push(knot);
            }
        }
    }
    found
}
