// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A curve of space as it runs over the drawing: a row of places on it, and exact places found from there.

use super::sight::Sight;
use geom::{Curve, Segment};
use num::{Vec2, Vec3, root};
use std::f64::consts::TAU;

/// A whole circle has so many places, and a spline at least so many altogether.
const AROUND: f64 = 64.0;
const LEAST: usize = 32;
/// So many places lie between two knots of a spline: the first number, less with many knots, but not below the second.
const EACH: [usize; 2] = [6, 2];
/// The places altogether from which on a spline with many knots gets less between two of them.
const MANY: usize = 192;
/// The search for a place takes no more steps than this.
const STEPS: usize = 40;

/// Places along a curve, from its start to its end.
pub(super) struct Table {
    pub t: Vec<f64>,
    /// On the drawing, with the height as z.
    pub at: Vec<Vec3>,
    /// How far the curve is beside each straight piece at most, in millimetres.
    pub beside: Vec<f64>,
    /// Where the curve runs along the look for a moment and turns back on the drawing. They are among `t`, so that no
    /// straight piece runs to and fro.
    pub turns: Vec<f64>,
}

pub(super) fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.y)
}

impl Table {
    pub fn new(sight: &Sight, curve: &Segment) -> Table {
        let (start, end) = (curve.start, curve.end);
        let even =
            |from: f64, to: f64, count: usize| (0..count).map(move |i| from + (to - from) * i as f64 / count as f64);
        let mut t: Vec<f64> = match &curve.curve {
            Curve::Line { .. } => vec![start],
            Curve::Circle { .. } | Curve::Ellipse { .. } => {
                let count = ((end - start).abs() / TAU * AROUND).ceil() as usize;
                even(start, end, count.max(2)).collect()
            }
            Curve::Spline(spline) => {
                let (low, high) = (start.min(end), start.max(end));
                let mut stops = vec![low];
                stops.extend(spline.knots.iter().copied().filter(|&t| t > low && t < high));
                stops.push(high);
                stops.dedup();
                if end < start {
                    stops.reverse();
                }
                let parts = stops.len() - 1;
                let each = MANY.div_ceil(parts).clamp(EACH[1], EACH[0]).max(LEAST.div_ceil(parts));
                let each = if spline.degree == 1 { 1 } else { each };
                stops.windows(2).flat_map(|two| even(two[0], two[1], each)).collect()
            }
        };
        t.push(end);
        let turns = turns(sight, curve, &t);
        for &turn in &turns {
            let place = t.partition_point(|&t| if start < end { t < turn } else { t > turn });
            if t[place] != turn {
                t.insert(place, turn);
            }
        }
        let point = |t: f64| sight.point(curve.curve.point(t));
        let at: Vec<Vec3> = t.iter().map(|&t| point(t)).collect();
        let is_straight = matches!(curve.curve, Curve::Line { .. });
        let beside = (0..t.len() - 1).map(|i| {
            if is_straight {
                return 0.0;
            }
            let far = |share: f64| {
                let p = flat(point(t[i] + (t[i + 1] - t[i]) * share));
                (p - on_line(p, flat(at[i]), flat(at[i + 1])).1).length()
            };
            // Bends that all three places miss would need a curve that turns to and fro between two places
            1.5 * far(0.25).max(far(0.5)).max(far(0.75))
        });
        Table { beside: beside.collect(), t, at, turns }
    }

    pub fn chord(&self, i: usize) -> [Vec2; 2] {
        [flat(self.at[i]), flat(self.at[i + 1])]
    }

    pub fn chords(&self) -> usize {
        self.beside.len()
    }
}

fn turns(sight: &Sight, curve: &Segment, t: &[f64]) -> Vec<f64> {
    let over = Over { sight, curve };
    let ways: Vec<Vec2> = t.iter().map(|&t| flat(over.at(t).1)).collect();
    let mut found = Vec::new();
    for i in 0..t.len() - 1 {
        if ways[i].dot(ways[i + 1]) < 0.0 {
            // The way before is the measure: the speed along it changes its sign
            let speed = |t: f64| (flat(over.at(t).1).dot(ways[i]), 0.0);
            found.extend(root(speed, t[i], t[i + 1]));
        }
    }
    found
}

/// The share of the way from a to b at which a line is nearest to p, and the point there.
pub(super) fn on_line(p: Vec2, a: Vec2, b: Vec2) -> (f64, Vec2) {
    let way = b - a;
    let size = way.dot(way);
    let share = if size > 0.0 { ((p - a).dot(way) / size).clamp(0.0, 1.0) } else { 0.0 };
    (share, a + way * share)
}

/// Where two straight pieces are nearest to each other: the shares of both ways, and how far they are apart.
pub(super) fn nearest_shares([a, b]: [Vec2; 2], [c, d]: [Vec2; 2]) -> (f64, f64, f64) {
    let (one, two) = (b - a, d - c);
    let size = one.cross(two);
    if size != 0.0 {
        let (s, u) = ((c - a).cross(two) / size, (c - a).cross(one) / size);
        if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&u) {
            return (s, u, 0.0);
        }
    }
    let mut best = (0.0, 0.0, f64::MAX);
    let mut consider = |s: f64, u: f64, far: f64| {
        if far < best.2 {
            best = (s, u, far);
        }
    };
    for (s, p) in [(0.0, a), (1.0, b)] {
        let (u, q) = on_line(p, c, d);
        consider(s, u, (p - q).length());
    }
    for (u, p) in [(0.0, c), (1.0, d)] {
        let (s, q) = on_line(p, a, b);
        consider(s, u, (p - q).length());
    }
    best
}

/// A curve over the drawing, with its first derivative there.
pub(super) struct Over<'a> {
    pub sight: &'a Sight,
    pub curve: &'a Segment,
}

impl Over<'_> {
    pub fn at(&self, t: f64) -> (Vec3, Vec3) {
        let [p, way, _] = self.curve.curve.derivatives(t);
        (self.sight.point(p), self.sight.way(p, way))
    }

    fn hold(&self, t: f64) -> f64 {
        t.clamp(self.curve.start.min(self.curve.end), self.curve.start.max(self.curve.end))
    }

    /// The parameter near `t` whose place on the drawing is nearest to a point, and how far it is.
    pub fn nearest(&self, p: Vec2, t: f64) -> (f64, f64) {
        let far = |t: f64| (flat(self.at(t).0) - p).length();
        let (mut t, mut least) = (t, far(t));
        for _ in 0..STEPS {
            let (at, way) = self.at(t);
            let way = flat(way);
            let size = way.dot(way);
            if size == 0.0 {
                break;
            }
            let mut step = (p - flat(at)).dot(way) / size;
            let mut next = self.hold(t + step);
            while far(next) > least && step.abs() > 1e-15 * (1.0 + t.abs()) {
                step /= 2.0;
                next = self.hold(t + step);
            }
            let now = far(next);
            if !(now < least) {
                break;
            }
            (t, least) = (next, now);
        }
        (t, least)
    }
}

/// Parameters near these at which two curves meet on the drawing, or come nearest to each other, and how far they are
/// apart there.
pub(super) fn meeting(one: &Over, two: &Over, mut s: f64, mut u: f64) -> (f64, f64, f64) {
    let gap = |s: f64, u: f64| flat(one.at(s).0) - flat(two.at(u).0);
    let mut least = gap(s, u).length();
    for _ in 0..STEPS {
        let (a, b) = (flat(one.at(s).1), flat(two.at(u).1));
        let from = gap(s, u);
        let size = a.cross(b);
        let (aa, bb) = (a.dot(a), b.dot(b));
        // Where both run nearly the same way, the step that makes the gap small and is itself small
        let (step_s, step_u) = if size.abs() > 1e-4 * (aa * bb).sqrt() {
            (-from.cross(b) / size, -from.cross(a) / size)
        } else if least <= super::stops::MEET {
            // They touch or run along each other here: a nearer place would only be one of rounding
            break;
        } else {
            let sum = aa + bb;
            if sum == 0.0 {
                break;
            }
            (-from.dot(a) / sum, from.dot(b) / sum)
        };
        let mut part = 1.0;
        let mut next = (one.hold(s + step_s), two.hold(u + step_u));
        while gap(next.0, next.1).length() >= least && part > 1e-6 {
            part /= 2.0;
            next = (one.hold(s + step_s * part), two.hold(u + step_u * part));
        }
        let now = gap(next.0, next.1).length();
        if !(now < least) {
            break;
        }
        ((s, u), least) = (next, now);
    }
    (s, u, least)
}
