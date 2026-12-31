// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves that lie on each other, each place once.
//!
//! Lines count before circles, circles before ellipses, and these before splines; of one kind the longer one stays whole.
//! Of every other curve only what lies on none of those is left. Where one curve begins or ceases to lie on another one,
//! one of the two ends, so only the parts between such ends are asked.

use super::Piece;
use crate::plane::TOUCH;
use geom::{Curve, Segment};
use num::Vec3;
use std::f64::consts::TAU;

/// So many places inside of a part have to lie on the other curve.
const LOOKS: usize = 9;

/// A curve that stays whole, with the box around it.
struct Kept {
    number: usize,
    low: Vec3,
    high: Vec3,
}

pub(super) fn once(mut pieces: Vec<Piece<Segment>>) -> Vec<Piece<Segment>> {
    let lengths: Vec<f64> = pieces.iter().map(|piece| piece.shape.length()).collect();
    let rank = |number: usize| match pieces[number].shape.curve {
        Curve::Line { .. } => 0,
        Curve::Circle { .. } => 1,
        Curve::Ellipse { .. } => 2,
        Curve::Spline(_) => 3,
    };
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    // Lengths that differ only in their last digits do not decide
    let long = |number: usize| (lengths[number] / TOUCH).round();
    order.sort_by(|&a, &b| rank(a).cmp(&rank(b)).then(long(b).total_cmp(&long(a))).then(a.cmp(&b)));
    let mut kept: Vec<Kept> = Vec::with_capacity(pieces.len());
    let mut parts: Vec<Vec<Segment>> = vec![Vec::new(); pieces.len()];
    for number in order {
        let (low, high) = pieces[number].shape.bounds();
        let mut left = vec![pieces[number].shape.clone()];
        for other in &kept {
            if apart(low, other.high) || apart(other.low, high) {
                continue;
            }
            let on = &pieces[other.number].shape;
            let mut has_met = false;
            let mut rest = Vec::with_capacity(left.len());
            for part in left {
                match beside(&part, on) {
                    Some(parts) => {
                        has_met = true;
                        rest.extend(parts);
                    }
                    None => rest.push(part),
                }
            }
            left = rest;
            if has_met {
                let of = pieces[number].of.clone();
                let own = &mut pieces[other.number].of;
                own.extend(of);
                own.sort_unstable();
                own.dedup();
            }
            if left.is_empty() {
                break;
            }
        }
        // The whole curve hides others, also where it was cut itself: what lies there is among those kept before it
        if !left.is_empty() {
            kept.push(Kept { number, low, high });
        }
        parts[number] = left;
    }
    let mut found = Vec::with_capacity(kept.len());
    for (piece, parts) in pieces.into_iter().zip(parts) {
        found.extend(parts.into_iter().map(|shape| Piece { shape, of: piece.of.clone() }));
    }
    found
}

/// The points that lie on no end of a curve and on no other point.
pub(super) fn points_once(points: Vec<Piece<Vec3>>, curves: &[Piece<Segment>]) -> Vec<Piece<Vec3>> {
    let ends: Vec<Vec3> =
        curves.iter().flat_map(|piece| [piece.shape.start_point(), piece.shape.end_point()]).collect();
    let near = |a: Vec3, b: Vec3| (a - b).length() <= TOUCH;
    let mut found: Vec<Piece<Vec3>> = Vec::new();
    for point in points {
        if ends.iter().any(|&end| near(end, point.shape)) {
            continue;
        }
        match found.iter_mut().find(|known| near(known.shape, point.shape)) {
            Some(known) => {
                known.of.extend(point.of);
                known.of.sort_unstable();
                known.of.dedup();
            }
            None => found.push(point),
        }
    }
    found
}

fn apart(low: Vec3, high: Vec3) -> bool {
    low.x > high.x + TOUCH || low.y > high.y + TOUCH || low.z > high.z + TOUCH
}

fn is_on(on: &Segment, p: Vec3) -> bool {
    (on.curve.point(on.nearest(p)) - p).length() <= TOUCH
}

/// What is left of a curve beside another one. `None` when nowhere a part of it lies there.
fn beside(own: &Segment, on: &Segment) -> Option<Vec<Segment>> {
    let point = |t: f64| own.curve.point(t);
    let (low, high) = (own.start.min(own.end), own.start.max(own.end));
    let mut stops = vec![low, high];
    for end in [on.start_point(), on.end_point()] {
        let t = own.nearest(end);
        if (point(t) - end).length() <= TOUCH {
            stops.push(t);
        }
    }
    stops.sort_by(f64::total_cmp);
    stops.dedup();
    // Ends within a hair of each other are one
    let length = |from: f64, to: f64| Segment { curve: own.curve.clone(), start: from, end: to }.length();
    let mut parts: Vec<([f64; 2], bool)> = Vec::new();
    for two in stops.windows(2) {
        let (from, to) = (two[0], two[1]);
        let is_short = length(from, to) <= TOUCH;
        let inside = |i: usize| point(from + (to - from) * i as f64 / (LOOKS + 1) as f64);
        let is_covered = is_short || (1..=LOOKS).all(|i| is_on(on, inside(i)));
        match parts.last_mut().filter(|last| last.1 == is_covered) {
            Some(last) => last.0[1] = to,
            None => parts.push(([from, to], is_covered)),
        }
    }
    let covers = parts.iter().any(|(two, is_covered)| *is_covered && length(two[0], two[1]) > TOUCH);
    if !covers {
        return None;
    }
    let mut left: Vec<[f64; 2]> = parts.into_iter().filter(|(_, is_covered)| !is_covered).map(|(two, _)| two).collect();
    // Around a whole circle the last part goes on in the first one
    let is_whole = own.curve.period().is_some() && high - low >= TAU - 1e-9;
    if is_whole && left.len() > 1 && left[0][0] == low && left[left.len() - 1][1] == high {
        let last = left.remove(left.len() - 1);
        left[0][0] = last[0] - (high - low);
    }
    let piece = |[from, to]: [f64; 2]| {
        let (start, end) = if own.start <= own.end { (from, to) } else { (to, from) };
        Segment { curve: own.curve.clone(), start, end }
    };
    Some(left.into_iter().map(piece).collect())
}
