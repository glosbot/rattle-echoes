// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A border as a walk of directions: edges over which the way turns evenly in one sense, and corners.

use super::OUTSIDE;
use crate::flat::flat;
use geom::{Curve, Segment};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// The most an edge turns, in radians. Longer ones are split.
const TURN: f64 = 1.0;
/// Angles closer than this, in radians, are one.
pub const SAME_WAY: f64 = 1e-9;

/// A stretch of one border: a piece with no point of inflection, or a corner of no length.
pub enum Step {
    /// A piece of a curve. Its direction of travel starts at `from` and turns by `turn`, which is 0 for a line.
    Edge { number: u32, segment: Segment, from: f64, turn: f64 },
    /// A corner of the border. The direction turns from `from` by `turn`, below 0 in a corner that bends inwards.
    Corner { at: Vec2, from: f64, turn: f64 },
}

/// The angle in (-π, π].
pub fn wrap(angle: f64) -> f64 {
    let a = angle.rem_euclid(TAU);
    if a > PI { a - TAU } else { a }
}

/// The direction of travel along a piece at a parameter, as an angle.
pub fn way(segment: &Segment, t: f64) -> Result<f64> {
    let v = flat(segment.curve.derivatives(t)[1]);
    let v = if segment.end >= segment.start { v } else { -v };
    if v.length() <= 0.0 {
        return Err(Error::refused("a curve of an area stands still somewhere"));
    }
    Ok(v.y.atan2(v.x))
}

/// The parameter of an edge at which the direction of travel is `angle`, which lies within the turn of the edge.
pub fn parameter(segment: &Segment, from: f64, turn: f64, angle: f64) -> Result<f64> {
    let goal = wrap(angle - (from + turn / 2.0)) + turn / 2.0;
    let share = (goal / turn).clamp(0.0, 1.0);
    if matches!(segment.curve, Curve::Circle { .. }) {
        return Ok(segment.start + (segment.end - segment.start) * share);
    }
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        let t = segment.start + (segment.end - segment.start) * middle;
        let so_far = wrap(way(segment, t)? - (from + turn / 2.0)) + turn / 2.0;
        if (so_far - goal) * turn.signum() < 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok(segment.start + (segment.end - segment.start) * (low + high) / 2.0)
}

/// The edges of one closed border, walked as given, and the corners between them.
pub fn walk(border: &[(u32, Segment)]) -> Result<Vec<Step>> {
    let mut edges = Vec::new();
    for (number, segment) in border {
        pieces(*number, segment, &mut edges)?;
    }
    let count = edges.len();
    let ends: Vec<(f64, f64)> = edges.iter().map(|(_, _, from, turn)| (*from, from + turn)).collect();
    // Of the corners: the turn from one edge to the next; a way that comes straight back has its sign decided by the
    // side to which the next edge goes.
    let mut turns = Vec::with_capacity(count);
    for i in 0..count {
        let next = (i + 1) % count;
        let mut turn = wrap(ends[next].0 - ends[i].1);
        if turn.abs() < SAME_WAY {
            turn = 0.0;
        }
        if turn.abs() > PI - 1e-6 {
            turn = PI * side(&edges[i].1, &edges[next].1, ends[i].1)?;
        }
        turns.push(turn);
    }
    let mut steps = Vec::with_capacity(2 * count);
    for (i, (number, segment, from, turn)) in edges.into_iter().enumerate() {
        let at = flat(segment.end_point());
        steps.push(Step::Edge { number, segment, from, turn });
        if turns[i] != 0.0 {
            steps.push(Step::Corner { at, from: ends[i].1, turn: turns[i] });
        }
    }
    Ok(steps)
}

/// Does the way that comes straight back turn left (+1) or right (-1)? The next edge lies to one side of the last.
fn side(last: &Segment, next: &Segment, angle: f64) -> Result<f64> {
    let normal = Vec2::new(-angle.sin(), angle.cos());
    let corner = flat(last.end_point());
    let reach = 0.01 * last.length().min(next.length());
    let at = |segment: &Segment, share: f64| {
        flat(segment.curve.point(segment.start + (segment.end - segment.start) * share))
    };
    let back = 1.0 - reach / last.length();
    let (a, b) = ((at(last, back) - corner).dot(normal), (at(next, reach / next.length()) - corner).dot(normal));
    if (b - a).abs() <= 1e-12 {
        return Err(Error::refused("a border of an area comes straight back on itself"));
    }
    Ok(if b > a { 1.0 } else { -1.0 })
}

type Edge = (u32, Segment, f64, f64);

/// Splits one piece of a border into edges that turn at most `TURN` and only one way.
fn pieces(number: u32, segment: &Segment, edges: &mut Vec<Edge>) -> Result<()> {
    if segment.length() <= 1e-9 {
        return Ok(());
    }
    match &segment.curve {
        Curve::Line { .. } => edges.push((number, segment.clone(), way(segment, segment.start)?, 0.0)),
        Curve::Circle { frame, .. } => {
            let total = (segment.end - segment.start) * frame.z.z.signum();
            let parts = (total.abs() / TURN).ceil().max(1.0) as usize;
            for k in 0..parts {
                let at = |k: usize| segment.start + (segment.end - segment.start) * k as f64 / parts as f64;
                let piece = Segment { curve: segment.curve.clone(), start: at(k), end: at(k + 1) };
                let from = way(&piece, piece.start)?;
                edges.push((number, piece, from, total / parts as f64));
            }
        }
        Curve::Ellipse { .. } => halved(number, segment, edges, 0)?,
        Curve::Spline(spline) => {
            let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
            let mut cuts = vec![low];
            cuts.extend(spline.knots.iter().copied().filter(|k| *k > low && *k < high));
            cuts.push(high);
            cuts.dedup();
            // Points of inflection: where the curvature changes its sign.
            let mut all = vec![low];
            for pair in cuts.windows(2) {
                let inside = |t: f64| pair[0] + (pair[1] - pair[0]) * t;
                let bend = |t: f64| {
                    let [_, v, a] = segment.curve.derivatives(t).map(flat);
                    v.cross(a)
                };
                const LOOKS: usize = 64;
                let mut last = (inside(0.001), bend(inside(0.001)));
                for k in 1..=LOOKS {
                    let t = inside((k as f64 / LOOKS as f64).min(0.999));
                    let value = bend(t);
                    if value * last.1 < 0.0 {
                        let (mut a, mut b) = (last.0, t);
                        for _ in 0..60 {
                            let m = (a + b) / 2.0;
                            if bend(m) * last.1 > 0.0 { a = m } else { b = m }
                        }
                        all.push((a + b) / 2.0);
                    }
                    if value != 0.0 {
                        last = (t, value);
                    }
                }
                all.push(pair[1]);
            }
            let mut parts: Vec<Segment> = Vec::new();
            for pair in all.windows(2).filter(|p| p[1] - p[0] > 1e-12) {
                let part = spline.piece(pair[0], pair[1]);
                let (a, b) = part.domain();
                let (start, end) = if segment.end >= segment.start { (a, b) } else { (b, a) };
                parts.push(Segment { curve: Curve::Spline(Arc::new(part)), start, end });
            }
            if segment.end < segment.start {
                parts.reverse();
            }
            for part in parts {
                match straight(&part) {
                    Some(line) => {
                        let from = way(&line, line.start)?;
                        edges.push((number, line, from, 0.0));
                    }
                    None => halved(number, &part, edges, 0)?,
                }
            }
        }
    }
    Ok(())
}

/// The line between the ends when the whole piece lies on it.
fn straight(segment: &Segment) -> Option<Segment> {
    let (a, b) = (segment.start_point(), segment.end_point());
    let way = flat(b - a).unit()?;
    for k in 1..16 {
        let p = segment.curve.point(segment.start + (segment.end - segment.start) * k as f64 / 16.0);
        if way.cross(flat(p - a)).abs() > 1e-9 {
            return None;
        }
    }
    let direction = (b - a).unit()?;
    let curve = Curve::Line { origin: a, direction };
    Some(Segment { curve, start: 0.0, end: (b - a).dot(direction) })
}

fn halved(number: u32, segment: &Segment, edges: &mut Vec<Edge>, depth: u32) -> Result<()> {
    let at = |share: f64| segment.start + (segment.end - segment.start) * share;
    let mut ways = Vec::with_capacity(9);
    for k in 0..=8 {
        ways.push(way(segment, at((k as f64 / 8.0).clamp(1e-12, 1.0 - 1e-12)))?);
    }
    let total: f64 = ways.windows(2).map(|w| wrap(w[1] - w[0])).sum();
    if total.abs() <= TURN && ways.windows(2).all(|w| wrap(w[1] - w[0]).abs() < 0.5) {
        let from = way(segment, segment.start)?;
        let to = way(segment, segment.end)?;
        let turn = wrap(to - from);
        edges.push((number, segment.clone(), from, turn));
        return Ok(());
    }
    if depth > 30 {
        return Err(Error::refused("a curve of an area turns too sharply for a Minkowski sum"));
    }
    for k in 0..2 {
        let part = Segment { curve: segment.curve.clone(), start: at(k as f64 / 2.0), end: at((k + 1) as f64 / 2.0) };
        halved(number, &part, edges, depth + 1)?;
    }
    Ok(())
}

/// A straight segment between two points.
pub fn line(a: Vec2, b: Vec2) -> Option<Segment> {
    let (a, b) = (Vec3::new(a.x, a.y, 0.0), Vec3::new(b.x, b.y, 0.0));
    let direction = (b - a).unit().filter(|_| (b - a).length() > OUTSIDE / 100.0)?;
    Some(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
}
