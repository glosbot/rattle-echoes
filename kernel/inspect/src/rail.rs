// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The edge curves, ready for many questions about their nearest place.

use geom::{Curve, Segment};
use num::Vec3;

/// So many places are laid on each piece of a spline between two knots.
const PLACES: usize = 8;
/// So many places make a block.
const BLOCK: usize = 16;
/// A place on the curve is found to this part of the way between two of them.
const FINE: f64 = 1e-13;

/// An edge curve with places along it.
pub(crate) struct Rail<'a> {
    curve: &'a Segment,
    /// Parameters that rise or fall, each with its point and with the length of the curve up to the next one, a little
    /// more than it is. Only for a spline: the other curves know their nearest place at once.
    places: Vec<(f64, Vec3, f64)>,
    /// Every so many places one, and the last: its number, and the length of the curve up to the next one of these.
    blocks: Vec<(usize, f64)>,
}

impl<'a> Rail<'a> {
    pub fn new(curve: &'a Segment) -> Rail<'a> {
        let mut places = Vec::new();
        if let Curve::Spline(spline) = &curve.curve {
            let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
            let mut ends = vec![low];
            ends.extend(spline.knots.iter().copied().filter(|&knot| knot > low && knot < high));
            ends.push(high);
            ends.dedup();
            let mut ts = vec![low];
            for pair in ends.windows(2) {
                let part = |i: usize| pair[0] + (pair[1] - pair[0]) * i as f64 / PLACES as f64;
                ts.extend((1..PLACES).map(part));
                ts.push(pair[1]);
            }
            for (i, &t) in ts.iter().enumerate() {
                let here = curve.curve.point(t);
                let long = ts.get(i + 1).map_or(0.0, |&next| {
                    let middle = curve.curve.point(0.5 * (t + next));
                    let two = (middle - here).length() + (curve.curve.point(next) - middle).length();
                    1.01 * two
                });
                places.push((t, here, long));
            }
        }
        let last = places.len().saturating_sub(1);
        let mut firsts: Vec<usize> = (0..last).step_by(BLOCK).collect();
        firsts.push(last);
        let long = |from: usize, to: usize| places[from..to].iter().map(|place| place.2).sum();
        let next = |i: usize| firsts.get(i + 1).copied().unwrap_or(last);
        let blocks = firsts.iter().enumerate().map(|(i, &first)| (first, long(first, next(i)))).collect();
        Rail { curve, places, blocks }
    }

    /// The parameter of the nearest place of the edge, between its ends.
    pub fn nearest(&self, p: Vec3) -> f64 {
        if self.places.is_empty() {
            return self.curve.nearest(p);
        }
        // Roughly first, from the ends of the blocks: then most blocks are too far away to be looked at.
        let away = |i: usize| (self.places[i].1 - p).dot(self.places[i].1 - p).sqrt();
        let ends: Vec<f64> = self.blocks.iter().map(|&(first, _)| away(first)).collect();
        let (mut least, mut best) = (f64::INFINITY, self.places[0].0);
        for (&(first, _), &away) in self.blocks.iter().zip(&ends) {
            if away < least {
                (least, best) = (away, self.places[first].0);
            }
        }
        for (pair, reach) in self.blocks.windows(2).zip(ends.windows(2)) {
            // On a way of this length between two places no point can be nearer than half of what is left.
            if 0.5 * (reach[0] + reach[1] - pair[0].1) >= least {
                continue;
            }
            let mut before = reach[0];
            for i in pair[0].0..pair[1].0 {
                let after = away(i + 1);
                if after < least {
                    (least, best) = (after, self.places[i + 1].0);
                }
                if 0.5 * (before + after - self.places[i].2) < least {
                    let t = self.between(p, self.places[i].0, self.places[i + 1].0);
                    let there = (self.curve.curve.point(t) - p).length();
                    if there < least {
                        (least, best) = (there, t);
                    }
                }
                before = after;
            }
        }
        best
    }

    /// The place between two parameters where the way to the point stands across the curve, or one of the two.
    fn between(&self, p: Vec3, low: f64, high: f64) -> f64 {
        // Below 0 the curve comes nearer to the point, above 0 it goes away.
        let slope = |t: f64| {
            let [point, first, second] = self.curve.curve.derivatives(t);
            (first.dot(point - p), first.dot(first) + second.dot(point - p))
        };
        if slope(low).0 >= 0.0 {
            return low;
        }
        if slope(high).0 <= 0.0 {
            return high;
        }
        let (mut a, mut b, mut t) = (low, high, 0.5 * (low + high));
        for _ in 0..60 {
            let (value, rise) = slope(t);
            if value < 0.0 {
                a = t
            } else {
                b = t
            }
            let step = t - value / rise;
            let next = if step > a && step < b { step } else { 0.5 * (a + b) };
            if (next - t).abs() <= FINE * (high - low) {
                return next;
            }
            t = next;
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::Spline;
    use std::sync::Arc;

    /// An S of three pieces: the nearest place is no farther than any of a thousand places, and the way there stands
    /// across the curve.
    #[test]
    fn no_place_of_a_spline_is_nearer() {
        let at = |x: f64, y: f64, z: f64| Vec3::new(x, y, z);
        let points = vec![
            at(0.0, 0.0, 0.0),
            at(9.0, 0.0, 1.0),
            at(9.0, 6.0, 0.0),
            at(0.0, 7.0, 3.0),
            at(1.0, 12.0, 0.0),
            at(9.0, 12.0, 0.0),
        ];
        let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 3.0, 4.0, 4.0, 4.0, 4.0];
        let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
        for (start, end) in [(0.0, 4.0), (3.5, 0.25)] {
            let curve = Segment { curve: Curve::Spline(Arc::new(spline.clone())), start, end };
            let rail = Rail::new(&curve);
            for i in 0..200 {
                let i = f64::from(i);
                let p = at((i * 0.7).sin() * 12.0, i * 0.08 - 2.0, (i * 1.3).cos() * 5.0);
                let t = rail.nearest(p);
                let found = (curve.curve.point(t) - p).length();
                for k in 0..=1000 {
                    let other = curve.curve.point(start + (end - start) * f64::from(k) / 1000.0);
                    assert!(found <= (other - p).length() + 1e-12, "{i} {k}");
                }
                assert!((curve.nearest(p) - t).abs() < 1e-7, "{i}");
            }
        }
    }
}
