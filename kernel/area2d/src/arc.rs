// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parts of ellipses and splines that turn by at most a right angle.
//!
//! All directions of such an arc lie within 45° of one direction, `ahead`. So it only goes forward along it, never
//! crosses itself, moves away from its start all the time, and is found from its projection on `ahead`.

use crate::flat::{Moments, flat, sector};
use geom::{Curve, Spline};
use num::Vec2;
use std::f64::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug)]
pub struct Arc<'a> {
    /// An ellipse or a spline in the plane z = 0.
    curve: &'a Curve,
    /// Of length 1, for a rising parameter.
    pub ahead: Vec2,
    /// No direction of the arc is farther away from `ahead` than this angle, at most 45°.
    pub spread: f64,
}

/// The directions from `first` + `low` to `first` + `high`, in radians counter-clockwise.
#[derive(Clone, Copy)]
struct Fan {
    first: Vec2,
    low: f64,
    high: f64,
}

/// A piece of a spline from one parameter to another. `fan` is `None` when it stays in one point.
struct Part {
    from: f64,
    to: f64,
    fan: Option<Fan>,
}

/// Pieces shorter than this are not cut any further. Only at a cusp they still turn by more than a right angle then.
const LEAST: f64 = 1e-7;

fn left(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

fn angle(from: Vec2, to: Vec2) -> f64 {
    from.cross(to).atan2(from.dot(to))
}

impl Fan {
    fn around(points: &[Vec2]) -> Option<Fan> {
        let mut legs = points.windows(2).map(|p| p[1] - p[0]).filter(|leg| leg.length() > 0.0);
        let first = legs.next()?;
        let (low, high) = legs.map(|leg| angle(first, leg)).fold((0f64, 0f64), |(l, h), a| (l.min(a), h.max(a)));
        Some(Fan { first, low, high })
    }

    fn with(self, other: Fan) -> Fan {
        let turn = angle(self.first, other.first);
        Fan { first: self.first, low: self.low.min(turn + other.low), high: self.high.max(turn + other.high) }
    }

    fn is_narrow(&self) -> bool {
        self.high - self.low <= FRAC_PI_2 * (1.0 + 1e-9)
    }

    fn middle(&self) -> Option<Vec2> {
        turned(self.first, (self.low + self.high) / 2.0).unit()
    }
}

fn turned(v: Vec2, angle: f64) -> Vec2 {
    let (sin, cos) = angle.sin_cos();
    v * cos + left(v) * sin
}

/// The zero of a function that only rises, given with its slope; an end when it has none between them.
fn zero(mut low: f64, mut high: f64, value: impl Fn(f64) -> (f64, f64)) -> f64 {
    if value(low).0 >= 0.0 {
        return low;
    }
    if value(high).0 <= 0.0 {
        return high;
    }
    let mut t = (low + high) / 2.0;
    for round in 1..200 {
        let (here, slope) = value(t);
        if here == 0.0 {
            return t;
        }
        if here < 0.0 {
            low = t
        } else {
            high = t
        }
        // Newton's method, and now and then a half where it creeps.
        let newton = t - here / slope;
        let next = if round % 4 != 0 && newton > low && newton < high { newton } else { (low + high) / 2.0 };
        if (next - t).abs() <= 1e-16 * (next.abs() + t.abs()) || next <= low || next >= high {
            return next;
        }
        t = next;
    }
    t
}

impl<'a> Arc<'a> {
    /// Cuts an ellipse or a spline into arcs, from the parameter `start` to a larger one.
    pub fn all(curve: &'a Curve, start: f64, end: f64) -> Vec<(Arc<'a>, f64, f64)> {
        if start >= end {
            return Vec::new();
        }
        let Curve::Spline(spline) = curve else {
            // At the ends of its axes.
            let first = (start / FRAC_PI_2 + 1e-9).floor() as i64 + 1;
            let mut ends = vec![start];
            ends.extend((first..).map(|i| i as f64 * FRAC_PI_2).take_while(|&t| t < end - 1e-9));
            ends.push(end);
            let direction = |t: f64| flat(curve.derivatives(t)[1]).unit().unwrap_or(Vec2::ZERO);
            let arc = |ends: &[f64]| {
                let [one, other] = [direction(ends[0]), direction(ends[1])];
                let ahead = (one + other).unit().unwrap_or(one);
                (Arc { curve, ahead, spread: angle(one, other).abs() / 2.0 }, ends[0], ends[1])
            };
            return ends.windows(2).map(arc).collect();
        };
        let mut arcs: Vec<Part> = Vec::new();
        for part in parts(spline, start, end) {
            if let Some(last) = arcs.last_mut() {
                let both = match (last.fan, part.fan) {
                    (Some(one), Some(other)) => Some(one.with(other)),
                    (one, other) => one.or(other),
                };
                if both.is_none_or(|fan| fan.is_narrow()) {
                    (last.to, last.fan) = (part.to, both);
                    continue;
                }
            }
            arcs.push(part);
        }
        let arc = |part: Part| {
            let fan = part.fan?;
            Some((Arc { curve, ahead: fan.middle()?, spread: (fan.high - fan.low) / 2.0 }, part.from, part.to))
        };
        arcs.into_iter().filter_map(arc).collect()
    }

    pub fn point(&self, t: f64) -> Vec2 {
        flat(self.curve.point(t))
    }

    /// The curve `scale` times as large, with the same parameters.
    pub fn curve(&self, scale: f64) -> Curve {
        match self.curve.clone() {
            Curve::Ellipse { mut frame, major, minor } => {
                frame.origin = frame.origin * scale;
                Curve::Ellipse { frame, major: major * scale, minor: minor * scale }
            }
            Curve::Spline(mut spline) if scale != 1.0 => {
                std::sync::Arc::make_mut(&mut spline).points.iter_mut().for_each(|p| *p = *p * scale);
                Curve::Spline(spline)
            }
            curve => curve,
        }
    }

    /// The parameter of the point whose projection on `ahead` is `place`, or of the end next to it.
    fn across(&self, place: f64, low: f64, high: f64) -> f64 {
        zero(low, high, |t| {
            let [point, way, _] = self.curve.derivatives(t);
            (flat(point).dot(self.ahead) - place, flat(way).dot(self.ahead))
        })
    }

    /// The point with both derivatives, at `high` and before it those of the arc itself: it may end at a kink.
    fn derivatives(&self, t: f64, low: f64, high: f64) -> [Vec2; 3] {
        let mut result = self.curve.derivatives(t).map(flat);
        if t >= high {
            let [_, way, bend] = self.curve.derivatives(high - 1e-12 * (high - low)).map(flat);
            result = [result[0], way, bend];
        }
        result
    }

    /// The parameter of a point from which every way along the arc leads away from p. For a point close to the arc it is
    /// the nearest one.
    pub fn nearest(&self, p: Vec2, low: f64, high: f64) -> f64 {
        let mut t = self.across(p.dot(self.ahead), low, high);
        for _ in 0..50 {
            let [point, way, bend] = self.derivatives(t, low, high);
            let (away, square) = (point - p, way.dot(way));
            let slope = square + away.dot(bend);
            let next = (t - away.dot(way) / if slope > square / 4.0 { slope } else { square }).clamp(low, high);
            if (self.point(next) - p).length() < away.length() {
                t = next;
            } else {
                break;
            }
        }
        t
    }

    /// The arc from a to b lies in the parallelogram with sides in its outermost directions; these are the other two
    /// corners.
    pub fn corners(&self, a: Vec2, b: Vec2) -> [Vec2; 2] {
        let spread = self.spread + 1e-6;
        let [one, other] = [turned(self.ahead, -spread), turned(self.ahead, spread)];
        let (way, sine) = (b - a, one.cross(other));
        [a + one * (way.cross(other) / sine), a + other * (one.cross(way) / sine)]
    }

    /// The step from the start to the point of the arc at this distance from it, or to the end when that is nearer.
    pub fn away(&self, start: f64, end: f64, distance: f64) -> Vec2 {
        let from = self.point(start);
        let part = zero(0.0, 1.0, |part| {
            let [point, way, _] = self.curve.derivatives(start + (end - start) * part);
            let step = flat(point) - from;
            (step.dot(step) - distance * distance, 2.0 * step.dot(flat(way)) * (end - start))
        });
        let step = self.point(start + (end - start) * part) - from;
        if step == Vec2::ZERO { self.point(end) - from } else { step }
    }

    /// How far to the left of the arc a point near it lies, for a rising parameter. Negative to the right.
    pub fn side(&self, p: Vec2, low: f64, high: f64) -> f64 {
        let t = self.nearest(p, low, high);
        let [point, way, _] = self.derivatives(t, low, high);
        way.unit().unwrap_or(self.ahead).cross(p - point)
    }

    /// Does p lie between the arc and its chord? It lies to the left of the chord, or to the right of it.
    pub fn is_beyond(&self, start: f64, end: f64, p: Vec2, to_the_left: bool) -> bool {
        let (low, high) = (start.min(end), start.max(end));
        let place = p.dot(self.ahead);
        if place <= self.point(low).dot(self.ahead) || place >= self.point(high).dot(self.ahead) {
            return false;
        }
        let height = (self.point(self.across(place, low, high)) - p).dot(left(self.ahead));
        if to_the_left == (start < end) { height > 0.0 } else { height < 0.0 }
    }

    /// Adds what lies between the arc and its chord, with places counted from `about`.
    pub fn moments(&self, start: f64, end: f64, about: Vec2, sum: &mut Moments) {
        let spline = match self.curve {
            Curve::Spline(spline) => spline,
            Curve::Ellipse { frame, major, minor } => {
                let axes = [flat(frame.x) * *major, flat(frame.y) * *minor];
                return sector(axes, flat(frame.origin) - about, [start, end], sum);
            }
            _ => return,
        };
        let from = self.point(start);
        let (low, high) = (start.min(end), start.max(end));
        let first = spline.knots.partition_point(|&k| k <= low);
        let inner = spline.knots[first..].iter().copied().take_while(|&k| k < high);
        let mut last = low;
        let mut all = Moments::NOTHING;
        for t in inner.chain([high]).filter(|&t| t > low) {
            if t > last {
                let whole = swept(spline, from, last, t);
                add(&mut all, &finer(spline, from, last, t, whole, 0));
                last = t;
            }
        }
        let sign = if start < end { 1.0 } else { -1.0 };
        sum.add(all.area * sign, from - about);
        sum.first = sum.first + all.first * sign;
    }
}

fn add(sum: &mut Moments, other: &Moments) {
    sum.area += other.area;
    sum.first = sum.first + other.first;
}

/// What the line from `from` to the curve sweeps over between two parameters without a knot in between.
fn swept(spline: &Spline, from: Vec2, low: f64, high: f64) -> Moments {
    let (middle, half) = ((low + high) / 2.0, (high - low) / 2.0);
    let mut sum = Moments::NOTHING;
    for (place, weight) in GAUSS {
        for t in [middle - half * place, middle + half * place] {
            let [point, way, _] = spline.derivatives(t);
            let arm = flat(point) - from;
            // A triangle, with its centre at two thirds of the way.
            sum.add(arm.cross(flat(way)) / 2.0 * weight * half, arm * (2.0 / 3.0));
        }
    }
    sum
}

/// The same, exact but for rounding.
fn finer(spline: &Spline, from: Vec2, low: f64, high: f64, whole: Moments, depth: usize) -> Moments {
    if spline.weights.is_empty() && spline.degree <= EXACT || depth > 12 {
        return whole;
    }
    let middle = (low + high) / 2.0;
    let halves = [swept(spline, from, low, middle), swept(spline, from, middle, high)];
    let mut both = halves[0];
    add(&mut both, &halves[1]);
    let size = (flat(spline.point(high)) - from).length().max((flat(spline.point(low)) - from).length());
    let near = 1e-14 * size * (size + from.length());
    if (both.area - whole.area).abs() <= near && (both.first - whole.first).length() <= near * size {
        return both;
    }
    let mut both = finer(spline, from, low, middle, halves[0], depth + 1);
    add(&mut both, &finer(spline, from, middle, high, halves[1], depth + 1));
    both
}

/// Up to this degree the rule below makes no error: the first moment has a degree of three times as much, less one.
const EXACT: usize = 6;

/// Places and weights of Gauss' rule with ten points, for the half from 0 to 1.
const GAUSS: [(f64, f64); 5] = [
    (0.148_874_338_981_631_2, 0.295_524_224_714_752_9),
    (0.433_395_394_129_247_2, 0.269_266_719_309_996_4),
    (0.679_409_568_299_024_4, 0.219_086_362_515_982_04),
    (0.865_063_366_688_984_5, 0.149_451_349_150_580_6),
    (0.973_906_528_517_171_7, 0.066_671_344_308_688_14),
];

/// Cuts a spline at its knots and further until each piece turns by at most a right angle. The directions of a curve
/// without a knot inside lie between those of the lines from each of its points to the next.
fn parts(spline: &Spline, start: f64, end: f64) -> Vec<Part> {
    let mut places = vec![start];
    places.extend(spline.knots.iter().copied().filter(|&k| k > start && k < end));
    places.push(end);
    places.dedup();
    let mut waiting: Vec<Spline> = places.windows(2).rev().map(|p| spline.piece(p[0], p[1])).collect();
    let mut found = Vec::new();
    while let Some(piece) = waiting.pop() {
        let points: Vec<Vec2> = piece.points.iter().map(|&p| flat(p)).collect();
        let fan = Fan::around(&points);
        let (from, to) = piece.domain();
        let length: f64 = points.windows(2).map(|p| (p[1] - p[0]).length()).sum();
        let middle = (from + to) / 2.0;
        if fan.is_none_or(|fan| fan.is_narrow()) || length < LEAST || middle <= from || middle >= to {
            found.push(Part { from, to, fan });
        } else {
            let (one, other) = piece.split(middle);
            waiting.extend([other, one]);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flat::{Flat, Shape};
    use crate::test::{Random, some_ellipse, some_spline};
    use geom::Segment;
    use std::f64::consts::TAU;

    fn arcs(segment: &Segment) -> Vec<Flat<'_>> {
        let mut found = Vec::new();
        Flat::all(segment, &mut found);
        found
    }

    fn some_curve(random: &mut Random) -> Segment {
        if random.below(3) == 0 { some_ellipse(random, 10.0) } else { some_spline(random, 10.0) }
    }

    #[test]
    fn arcs_follow_each_other_and_only_go_forward() {
        let mut random = Random::new(31);
        let mut count = 0;
        for _ in 0..500 {
            let curve = some_curve(&mut random);
            let arcs = arcs(&curve);
            count += arcs.len();
            assert_eq!((arcs[0].start, arcs[arcs.len() - 1].end), (curve.start, curve.end));
            assert!(arcs.windows(2).all(|pair| pair[0].end == pair[1].start));
            for flat in arcs {
                let Shape::Arc(arc) = flat.shape else { panic!("{flat:?}") };
                let bounds = flat.bounds().wider(1e-12);
                for i in 0..=30 {
                    let t = flat.start + (flat.end - flat.start) * i as f64 / 30.0;
                    let [point, way, _] = arc.derivatives(t, flat.start, flat.end);
                    assert!(way.dot(arc.ahead) >= way.length() * (0.5f64.sqrt() - 1e-6), "{curve:?} at {t}");
                    assert!(bounds.touches(&crate::boxes::Box2::around(&[point])));
                }
            }
        }
        assert!(count > 1000, "{count}");
    }

    #[test]
    fn nearest_points_and_points_at_a_distance() {
        let mut random = Random::new(32);
        for _ in 0..300 {
            let curve = some_curve(&mut random);
            for flat in arcs(&curve) {
                let t = flat.start + (flat.end - flat.start) * random.unit();
                let [point, way, bend] = curve.curve.derivatives(t).map(super::flat);
                let radius = way.length().powi(3) / way.cross(bend).abs();
                if radius < 1e-3 {
                    continue;
                }
                let off = 1e-5 * (random.unit() - 0.5);
                let found = flat.nearest(point + left(way) * (off / way.length()));
                let miss = (flat.point(found) - point).length();
                assert!(miss < 1e-9, "{miss:e} {curve:?} {} {} {t} {found} {off}", flat.start, flat.end);
                let distance = (flat.point(flat.end) - flat.point(flat.start)).length() * random.unit();
                let Shape::Arc(arc) = flat.shape else { panic!() };
                for (start, end) in [(flat.start, flat.end), (flat.end, flat.start)] {
                    let step = arc.away(start, end, distance);
                    assert!((step.length() - distance).abs() < 1e-12);
                    let there = flat.point(start) + step;
                    assert!((flat.point(flat.nearest(there)) - there).length() < 1e-12);
                }
            }
        }
    }

    /// Against many short lines, and looked at from points on both sides.
    #[test]
    fn moments_and_turning_agree_with_short_lines() {
        let mut random = Random::new(33);
        for _ in 0..200 {
            let curve = some_curve(&mut random);
            for flat in arcs(&curve) {
                let Shape::Arc(arc) = flat.shape else { panic!() };
                let (start, end) = if random.below(2) == 0 { (flat.start, flat.end) } else { (flat.end, flat.start) };
                let points: Vec<Vec2> = (0..=1000).map(|i| arc.point(start + (end - start) * i as f64 / 1e3)).collect();
                let size = (points[1000] - points[0]).length();
                if size < 1e-3 {
                    continue;
                }
                let about = random.point(10.0);
                let mut exact = Moments::NOTHING;
                Flat { start, end, ..flat }.moments(about, &mut exact);
                let mut sum = Moments::NOTHING;
                points.windows(2).for_each(|p| sum.add_triangle(p[0] - about, p[1] - about));
                assert!((exact.area - sum.area).abs() < 1e-5 * size * size, "{exact:?} {sum:?}");
                assert!((exact.first - sum.first).length() < 1e-5 * size * size * 30.0, "{exact:?} {sum:?}");
                for _ in 0..20 {
                    let p = points[random.below(1001)] + random.point(size / 3.0) - random.point(size / 3.0);
                    if points.iter().any(|&q| (q - p).length() < 0.01 * size) {
                        continue;
                    }
                    let steps: f64 = points.windows(2).map(|q| angle(q[0] - p, q[1] - p)).sum();
                    let turning = Flat { start, end, ..flat }.turning(p);
                    assert!((turning - steps).abs() < 1e-9 && turning.abs() < TAU, "{turning} {steps}");
                }
            }
        }
    }
}
