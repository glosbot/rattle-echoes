// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a loft begins on an outline that has no corner to begin with.
//!
//! The rule: **the skin twists least**. The middles of two neighbouring outlines are put on each other, one of them
//! without a twist (or as a centre line carries it). Then the start of the second one is moved along it until the points
//! that belong together are closest, all of them at once: the sum of the squares of their distances is smallest. So the
//! places where the outlines happen to begin decide nothing, and a small change of an outline moves the skin a little.
//!
//! Only where two starts are as good as each other, as from a square with round corners to the same one turned by half a
//! right angle, a small change can decide between them. Of equal ones that one counts which turns the skin
//! counter-clockwise, seen against the normal of the section.
//!
//! In a closed loft the skin has to come back to its first start. What is missing there is shared out evenly over all
//! sections.
//!
//! A caller who wants another start names it with one line in `LoftWays::joined`.

use super::ring::{Ring, Side};
use num::Vec3;
use std::f64::consts::TAU;

/// So many starts are tried at first.
const TRIED: usize = 256;
/// An outline is asked at so many places. The start is right to about the square of the step between them.
const PLACES: usize = 1024;
/// Every strip is asked at so many places at least.
const LEAST: usize = 8;
/// Starts whose sums differ by less than this part are as good as each other.
const SAME_SUM: f64 = 1e-9;
/// Steps towards the best start.
const STEPS: usize = 60;

/// A place on an outline, seen from its middle, and the part of the outline for which it stands.
#[derive(Clone, Copy)]
pub(super) struct Spoke {
    /// Its part of the way around, from 0 to 1.
    pub share: f64,
    pub weight: f64,
    pub out: Vec3,
}

/// The places on an outline whose strips begin at `starts` and have the parts `shares` of the whole way around.
pub(super) fn spokes(ring: &Ring, middle: Vec3, starts: &[f64], shares: &[f64]) -> Vec<Spoke> {
    let mut result = Vec::new();
    let mut before = 0.0;
    for (ends, share) in starts.windows(2).zip(shares) {
        let count = LEAST.max((share * PLACES as f64).ceil() as usize);
        for i in 0..count {
            let part = (i as f64 + 0.5) / count as f64;
            let out = ring.place_at(ends[0] + (ends[1] - ends[0]) * part, Side::Ahead).0 - middle;
            result.push(Spoke { share: before + share * part, weight: share / count as f64, out });
        }
        before += share;
    }
    result
}

/// The outline by its length, for many questions: its points, seen from its middle, and its directions at even steps. In
/// between it is a curve of degree 3, which is right to the fourth power of the step.
struct Table {
    places: Vec<(Vec3, Vec3)>,
    step: f64,
}

impl Table {
    fn new(ring: &Ring, middle: Vec3) -> Table {
        let step = ring.length / PLACES as f64;
        let place = |i: usize| {
            let (point, way) = ring.place_at(step * i as f64, Side::Ahead);
            (point - middle, way)
        };
        Table { places: (0..PLACES).map(place).collect(), step }
    }

    /// The point and the direction at a part of the way around, which can lie beyond the start.
    fn at(&self, share: f64) -> (Vec3, Vec3) {
        let along = share.rem_euclid(1.0) * PLACES as f64;
        let i = along as usize;
        let t = along - i as f64;
        let ((a, leaves), (b, enters)) = (self.places[i % PLACES], self.places[(i + 1) % PLACES]);
        let (leaves, enters, over) = (leaves * self.step, enters * self.step, b - a);
        let (two, three) = (over * 3.0 - leaves * 2.0 - enters, leaves + enters - over * 2.0);
        (a + (leaves + (two + three * t) * t) * t, (leaves + (two * 2.0 + three * (3.0 * t)) * t) / self.step)
    }
}

/// Where the outline has to begin so that the skin twists least, as a length along it, and by which angle the skin turns
/// then on its way there. `before` are the places on the outline before it, already carried into the plane of this one,
/// and `normal` is the normal that both are walked around.
pub(super) fn least_twist(before: &[Spoke], ring: &Ring, middle: Vec3, normal: Vec3) -> (f64, f64) {
    let length = ring.length;
    let table = Table::new(ring, middle);
    let rough = |first: usize| -> f64 {
        let near = |share: f64| ((share + first as f64 / TRIED as f64) * PLACES as f64).round() as usize;
        before.iter().map(|spoke| spoke.weight * spoke.out.dot(table.places[near(spoke.share) % PLACES].0)).sum()
    };
    let sums: Vec<f64> = (0..TRIED).map(rough).collect();
    // How the sum changes when the start moves on, and the sum itself with the part that says how far it turns
    let slope = |first: f64| -> f64 {
        before.iter().map(|spoke| spoke.weight * spoke.out.dot(table.at(first / length + spoke.share).1)).sum()
    };
    let whole = |first: f64| -> (f64, f64) {
        before.iter().fold((0.0, 0.0), |(along, around), spoke| {
            let out = table.at(first / length + spoke.share).0;
            (along + spoke.weight * spoke.out.dot(out), around + spoke.weight * spoke.out.cross(out).dot(normal))
        })
    };
    let highest = sums.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let size = sums.iter().map(|sum| sum.abs()).fold(0.0, f64::max);
    let mut best: Option<(f64, f64, f64)> = None;
    for i in 0..TRIED {
        let (left, own, right) = (sums[(i + TRIED - 1) % TRIED], sums[i], sums[(i + 1) % TRIED]);
        if own < left || own <= right || own < highest - 0.01 * size {
            continue;
        }
        let step = length / TRIED as f64;
        let first = top(&slope, step * (i as f64 - 1.0), step * (i as f64 + 1.0), 1e-13 * length);
        let (sum, around) = whole(first);
        let turn = around.atan2(sum);
        let better = best.is_none_or(|(most, angle, _)| {
            sum > most + SAME_SUM * size || sum >= most - SAME_SUM * size && turn > angle + SAME_SUM
        });
        if better {
            best = Some((sum, turn, first));
        }
    }
    let (_, turn, first) = best.unwrap_or((0.0, 0.0, 0.0));
    let first = first.rem_euclid(length);
    // The start of the outline itself is a place that others know
    (if first.min(length - first) < 1e-6 * length { 0.0 } else { first }, turn)
}

/// Where a slope that is above 0 at `low` and below 0 at `high` goes through 0, within `near`.
fn top(slope: &impl Fn(f64) -> f64, mut low: f64, mut high: f64, near: f64) -> f64 {
    let (mut above, mut below) = (slope(low), slope(high));
    if above <= 0.0 || below >= 0.0 {
        return (low + high) / 2.0;
    }
    let mut last = 0;
    for _ in 0..STEPS {
        // Regula falsi; an end that stays twice counts half
        let middle = (low * below - high * above) / (below - above);
        let here = slope(middle);
        if here == 0.0 || high - low <= near {
            return middle;
        }
        if here > 0.0 {
            if middle - low <= near {
                return middle;
            }
            (low, above) = (middle, here);
            if last > 0 {
                below /= 2.0;
            }
            last = 1;
        } else {
            if high - middle <= near {
                return middle;
            }
            (high, below) = (middle, here);
            if last < 0 {
                above /= 2.0;
            }
            last = -1;
        }
    }
    (low + high) / 2.0
}

/// How far each of `count` sections has to give way so that a closed skin of one strip comes back to its first start, as
/// a part of the way around. `first` is where the skin would arrive, as a part of the outline too, and `turn` the angle
/// by which it has turned until there. Of all ways the one on which the skin turns least on the whole.
pub(super) fn give_way(first: f64, turn: f64, count: usize) -> Vec<f64> {
    let rounds = (first - turn / TAU).round();
    (0..count).map(|i| (first - rounds) * i as f64 / count as f64).collect()
}
