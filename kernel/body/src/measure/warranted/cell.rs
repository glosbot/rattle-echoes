// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Integrals over the region between a border and the start of the second parameter, with a largest error.
//!
//! Gauss's rule with n places is wrong by no more than 64/15 M / (r^2n (1 - 1/r²)) for a function that is analytic and at
//! most M within the ellipse of radius r around the step from -1 to 1: Trefethen, "Is Gauss quadrature better than
//! Clenshaw-Curtis?" (2008), theorem 4.5. `Chart::size` gives M. So the error is a bound, not a guess from a second rule.

use super::chart::{Around, Cell, Chart};
use super::cheb::{Cheb, ELLIPSES, between, high, wide};
use super::number::Sums;
use num::Vec3;

/// Gauss's places and weights: right for polynomials up to degree 19.
pub(super) const TEN: [(f64, f64); 10] = [
    (-0.973_906_528_517_171_7, 0.066_671_344_308_688_1),
    (-0.865_063_366_688_984_5, 0.149_451_349_150_580_6),
    (-0.679_409_568_299_024_4, 0.219_086_362_515_982_0),
    (-0.433_395_394_129_247_2, 0.269_266_719_309_996_3),
    (-0.148_874_338_981_631_2, 0.295_524_224_714_752_9),
    (0.148_874_338_981_631_2, 0.295_524_224_714_752_9),
    (0.433_395_394_129_247_2, 0.269_266_719_309_996_3),
    (0.679_409_568_299_024_4, 0.219_086_362_515_982_0),
    (0.865_063_366_688_984_5, 0.149_451_349_150_580_6),
    (0.973_906_528_517_171_7, 0.066_671_344_308_688_1),
];

/// Up to degree 5: enough along the straight lines of planes, cylinders and cones, where the products have degree 4.
const THREE: [(f64, f64); 3] =
    [(-0.774_596_669_241_483_4, 5.0 / 9.0), (0.0, 8.0 / 9.0), (0.774_596_669_241_483_4, 5.0 / 9.0)];

/// The rounding of one place and its products, as a part of them.
const ROUNDING: f64 = 1e-14;

/// A piece is halved no more often than this. After that the plain bound counts, which is always true.
const HALVINGS: u32 = 14;

/// All pieces of a face are halved no more often than this together. A face that folds along a line would need it.
const MOST: u32 = 50_000;

/// The widest step of an angle, in radians.
const ANGLE: f64 = 1.0;

/// What one region gives: the area with its moments, and the volume of the cone from the point `base` over it with
/// its moments. The volume follows from Gauss's theorem: p/3, p x/4 and p x y/5 have the divergences 1, x and x y.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Shell {
    pub area: Sums,
    pub volume: Sums,
}

impl Shell {
    pub fn add(&mut self, other: &Shell, factor: f64) {
        self.area.add(&other.area, factor);
        self.volume.add(&other.volume, factor);
    }

    /// Makes the errors larger by those of a strip of the surface with this area, no farther from the base than `far`.
    pub fn blur(&mut self, strip: f64, far: f64) {
        for (i, power) in [1.0, far, far * far].into_iter().enumerate() {
            self.area.off[i] += strip * power;
            self.volume.off[i] += strip * power * far / (3 + i) as f64;
        }
    }
}

/// A region: the first parameter and the end of the second one along a border, both over the step from -1 to 1, and
/// where the second one starts.
#[derive(Clone, Copy, Debug)]
struct Region {
    first: Cheb,
    /// From the start to the end of the second parameter.
    long: Cheb,
    start: f64,
    /// The part of that way that counts.
    from: f64,
    to: f64,
}

/// What stays the same for all regions of a face.
pub(super) struct Rule<'a> {
    pub chart: &'a Chart,
    /// Where the second parameter starts.
    pub start: f64,
    /// A piece is halved until the error of its area is below this.
    pub goal: f64,
    /// The error of a place itself, in mm.
    pub blur: f64,
    /// How many more times pieces of this face can be halved.
    left: std::cell::Cell<u32>,
}

impl<'a> Rule<'a> {
    pub fn new(chart: &'a Chart, start: f64, goal: f64, blur: f64) -> Rule<'a> {
        Rule { chart, start, goal, blur, left: std::cell::Cell::new(MOST) }
    }

    /// Adds the integral over the region from the start to a border that stays in one step between knots along both
    /// parameters, positive where the first parameter grows and the second lies above its start.
    pub fn add(&self, first: &Cheb, second: &Cheb, sum: &mut Shell) {
        let chart = self.chart;
        if first.reach(1.0) == 0.0 {
            return;
        }
        let across = chart.step(0, first.middle());
        if !chart.is_spline() {
            let long = second.plus(-self.start);
            let most = long.middle().abs() + long.reach(1.0);
            let parts = if chart.bends() { (most / ANGLE).ceil().max(1.0) as u32 } else { 1 };
            for i in 0..parts {
                let [from, to] = [i, i + 1].map(|i| f64::from(i) / f64::from(parts));
                self.region(Cell([0, 0]), &Region { first: *first, long, start: self.start, from, to }, 0, sum);
            }
            return;
        }
        // The start is a knot, the lower end of a step. From there through all whole steps to the one in which the border
        // lies; one below the start counts the other way.
        let (mut begin, last) = (chart.step(1, self.start), chart.step(1, second.middle()));
        // Beyond a seam the last digit may put the knot into the step before.
        let [low, top] = chart.edges(1, begin);
        if top - self.start < self.start - low {
            begin += 1;
        }
        for step in last.min(begin)..=last.max(begin - 1) {
            let [low, top] = chart.edges(1, step);
            let start = if step < begin { top } else { low };
            let long = if step == last {
                second.plus(-start)
            } else {
                Cheb::constant(if step < begin { low - top } else { top - low })
            };
            let region = Region { first: *first, long, start, from: 0.0, to: 1.0 };
            self.region(Cell([across, step]), &region, 0, sum);
        }
    }

    fn region(&self, cell: Cell, region: &Region, halvings: u32, sum: &mut Shell) {
        let Region { first, long, start, from, to } = *region;
        let slope = first.slope();
        let (middle, half) = (0.5 * (from + to), 0.5 * (to - from));
        // Bounds of the integrand, over the ellipse of one radius for each of the two ways.
        let around = |along: f64, across: f64| {
            let a = first.reach(along);
            let loose = long.reach(along);
            let deep = long.middle().abs() * half;
            let b = Around {
                middle: start + middle * long.middle(),
                far: deep * wide(across) + loose * (middle + half * wide(across)),
                side: deep * high(across) + if along > 1.0 { loose } else { 0.0 } + loose * half * high(across),
            };
            let a = Around { middle: first.middle(), far: a, side: if along > 1.0 { a } else { 0.0 } };
            (a, b)
        };
        let (a, b) = around(1.0, 1.0);
        let near = self.chart.near(cell, [a.middle, a.far], [b.middle, b.far]);
        // How far the places are, the size of the integrand, and whether the size of the normal has no kink.
        let bound = |along: f64, across: f64| {
            let (a, b) = around(along, across);
            let (normal, smooth, place) = near.as_ref().map_or_else(
                || {
                    let size = self.chart.size(cell, a, b);
                    (size.ways[0] * size.ways[1], true, size.place)
                },
                |near| near.size([a.middle, a.far], [b.middle, b.far]),
            );
            let more = (slope.middle().abs() + slope.reach(along)) * (long.middle().abs() + long.reach(along)) * half;
            (place, more * normal, smooth)
        };
        let across: &[(f64, f64)] = if self.chart.is_spline() || self.chart.bends() { &TEN } else { &THREE };
        let rest =
            |count: usize, radius: f64| 64.0 / 15.0 * radius.powi(-2 * count as i32) / (1.0 - 1.0 / (radius * radius));
        // The errors of the area and of the volume, each for the amount and the two kinds of moments: those grow with the
        // place, so that another ellipse can be the best for them. What is true in any case: neither the integral nor
        // the sum is larger than 4 times the bound on the step itself.
        let (far, plain, clear) = bound(1.0, 1.0);
        let grown = |error: f64, place: f64| {
            let far = place.max(far);
            let moments = [error, error * far, error * far * far];
            [moments, moments.map(|error| error * far)]
        };
        let mut best = [grown(8.0 * plain, far); 2];
        for radius in ELLIPSES {
            for (way, count) in [TEN.len(), across.len()].into_iter().enumerate() {
                let (place, most, smooth) = if way == 0 { bound(radius, 1.0) } else { bound(1.0, radius) };
                let found = grown(2.0 * rest(count, radius) * most, place);
                for kind in 0..2 {
                    if kind == 1 || smooth {
                        for i in 0..3 {
                            best[way][kind][i] = best[way][kind][i].min(found[kind][i]);
                        }
                    }
                }
            }
        }
        // All as parts of an area.
        let far = far.max(f64::MIN_POSITIVE);
        let worst = |way: usize| {
            let [area, volume] = best[way];
            let parts = [area[0], area[1] / far, volume[0] / far, volume[1] / (far * far)];
            parts.into_iter().fold(0.0, f64::max)
        };
        if halvings < HALVINGS && self.left.get() > 0 && worst(0) + worst(1) > self.goal {
            self.left.set(self.left.get() - 1);
            // Where the area has no bound but the plain one, the normal says which way it changes more.
            let turns = near.as_ref().map_or([0.0; 2], |near| near.turns);
            let first_way = if clear { worst(0) >= worst(1) } else { turns[0] >= turns[1] };
            let parts = if first_way {
                [(-1.0, 0.0), (0.0, 1.0)].map(|(a, b)| Region {
                    first: first.part(a, b),
                    long: long.part(a, b),
                    ..*region
                })
            } else {
                [Region { to: middle, ..*region }, Region { from: middle, ..*region }]
            };
            for part in &parts {
                self.region(cell, part, halvings + 1, sum);
            }
            return;
        }
        let mut one = Shell::default();
        let mut whole = 0.0;
        for (t, share) in TEN {
            let (a, deep) = (first.at(t), long.at(t));
            let part = share * slope.at(t) * deep * half;
            for &(s, weight) in across {
                let (p, by_a, by_b) = self.chart.at(cell, a, start + between(from, to, s) * deep);
                let normal = by_a.cross(by_b);
                let (size, weight) = (normal.length(), part * weight);
                one.area.put(size * weight, p);
                one.volume.put(p.dot(normal) * weight, p);
                whole += size * weight.abs();
            }
        }
        for (i, by) in [3.0, 4.0, 5.0].into_iter().enumerate() {
            if i == 0 {
                one.volume.amount /= by;
            } else if i == 1 {
                one.volume.first = one.volume.first.map(|x| x / by);
            } else {
                one.volume.second = one.volume.second.map(|x| x / by);
            }
            let power = i as i32;
            for [area, volume] in best {
                one.area.off[i] += area[i];
                one.volume.off[i] += volume[i] / by;
            }
            // The rounding: of the products, and of the places themselves.
            let moved = f64::from(power) * far.powi((power - 1).max(0)) * self.blur;
            one.area.off[i] += whole * (ROUNDING * far.powi(power) + if i > 0 { moved } else { 0.0 });
            one.volume.off[i] += whole * (ROUNDING * far + self.blur) * far.powi(power);
        }
        sum.add(&one, 1.0);
    }
}

/// The base from which everything is counted, for a box around the body.
pub(super) fn base_of(low: Vec3, high: Vec3) -> Vec3 {
    low + (high - low) * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauss_is_right_up_to_twice_its_places() {
        for (rule, last) in [(&TEN[..], 19), (&THREE[..], 5)] {
            for power in 0..=last {
                let sum: f64 = rule.iter().map(|(t, weight)| weight * t.powi(power)).sum();
                let known = if power % 2 == 1 { 0.0 } else { 2.0 / f64::from(power + 1) };
                assert!((sum - known).abs() < 1e-15, "{power}: {sum}");
            }
        }
    }
}
