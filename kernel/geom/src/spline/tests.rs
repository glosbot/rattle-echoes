// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::{Curve, Frame, Segment, Spline, SplineSurface};
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The same numbers in every run.
pub(crate) struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    /// Between 0 and 1.
    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 12) as f64 / (1u64 << 52) as f64
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    pub fn whole(&mut self, low: usize, high: usize) -> usize {
        low + (self.next() * (high - low + 1) as f64) as usize
    }

    pub fn point(&mut self, size: f64) -> Vec3 {
        Vec3::new(self.between(-size, size), self.between(-size, size), self.between(-size, size))
    }

    pub fn knots(&mut self, degree: usize, inner: usize, open: bool) -> Vec<f64> {
        let mut knots = vec![2.0; degree + 1];
        for _ in 0..inner {
            let step = self.between(0.2, 2.0);
            let times = self.whole(1, degree.min(3));
            knots.extend(vec![knots[knots.len() - 1] + step; times]);
        }
        let last = knots[knots.len() - 1] + 1.0;
        knots.extend(vec![last; degree + 1]);
        if open {
            // Knots outside of the domain that are not all the same, as in closed splines without a seam
            let count = knots.len();
            for i in 0..degree {
                knots[i] -= (degree - i) as f64 * 0.7;
                knots[count - 1 - i] += (degree - i) as f64 * 0.4;
            }
        }
        knots
    }

    pub fn curve(&mut self, degree: usize, weighted: bool, open: bool) -> Spline {
        let inner = self.whole(0, 5);
        let knots = self.knots(degree, inner, open);
        let count = knots.len() - degree - 1;
        let points = (0..count).map(|i| Vec3::new(i as f64 * 3.0, 0.0, 0.0) + self.point(3.0)).collect();
        let weights = if weighted { (0..count).map(|_| self.between(0.4, 2.0)).collect() } else { Vec::new() };
        Spline { degree, knots, points, weights }
    }

    pub fn surface(&mut self, degree_u: usize, degree_v: usize, weighted: bool, open: bool) -> SplineSurface {
        let (inner_u, inner_v) = (self.whole(0, 3), self.whole(0, 3));
        let (knots_u, knots_v) = (self.knots(degree_u, inner_u, open), self.knots(degree_v, inner_v, open));
        let (count_u, count_v) = (knots_u.len() - degree_u - 1, knots_v.len() - degree_v - 1);
        let mut points = Vec::new();
        let mut weights = Vec::new();
        for i in 0..count_u {
            for j in 0..count_v {
                points.push(Vec3::new(i as f64 * 3.0, j as f64 * 3.0, 0.0) + self.point(1.2));
                if weighted {
                    weights.push(self.between(0.4, 2.0));
                }
            }
        }
        SplineSurface { degree_u, degree_v, knots_u, knots_v, points, weights }
    }
}

/// Even steps and the knots.
fn places(knots: &[f64], (first, last): (f64, f64), steps: usize) -> Vec<f64> {
    let mut places: Vec<f64> = (0..=steps).map(|i| first + (last - first) * i as f64 / steps as f64).collect();
    places.extend(knots.iter().filter(|&&knot| knot > first && knot < last));
    places.sort_by(f64::total_cmp);
    places.dedup();
    places
}

pub(crate) fn near(a: Vec3, b: Vec3, tolerance: f64) {
    assert!((a - b).length() <= tolerance, "{a:?} and {b:?} are {:e} apart", (a - b).length());
}

fn curves() -> Vec<Spline> {
    let mut dice = Dice::new(1);
    let mut result = Vec::new();
    for degree in [1, 2, 3, 3, 4, 5, 8, 14] {
        for (weighted, open) in [(false, false), (true, false), (false, true), (true, true)] {
            result.push(dice.curve(degree, weighted, open));
        }
    }
    result
}

fn surfaces() -> Vec<SplineSurface> {
    let mut dice = Dice::new(2);
    let mut result = Vec::new();
    for (degree_u, degree_v) in [(1, 1), (3, 3), (2, 5), (1, 8), (13, 1), (3, 2)] {
        for (weighted, open) in [(false, false), (true, false), (true, true)] {
            result.push(dice.surface(degree_u, degree_v, weighted, open));
        }
    }
    result
}

#[test]
fn curve_derivatives_follow_the_points() {
    for curve in curves() {
        curve.check().unwrap();
        let (first, last) = curve.domain();
        for i in 0..23 {
            let t = first + (last - first) * (i as f64 + 0.37) / 23.0;
            let h = 1e-5;
            if curve.knots.iter().any(|k| (k - t).abs() <= 2.0 * h) {
                continue;
            }
            let [_, one, two] = curve.derivatives(t);
            let (before, after) = (curve.derivatives(t - h), curve.derivatives(t + h));
            near((after[0] - before[0]) / (2.0 * h), one, 1e-5 * (1.0 + two.length()) * curve.degree as f64);
            near((after[1] - before[1]) / (2.0 * h), two, 1e-4 * (1.0 + two.length()) * curve.degree as f64);
        }
    }
}

#[test]
fn work_on_the_points_keeps_the_curve() {
    let mut dice = Dice::new(3);
    let matrix =
        Matrix { x: Vec3::Y, y: Vec3::Z * 2.0, z: Vec3::new(0.5, 0.0, -1.0), origin: Vec3::new(1.0, 2.0, 3.0) };
    for curve in curves() {
        let (first, last) = curve.domain();
        let middle = dice.between(first, last);
        let with_knot = curve.with_knot(middle, 2).with_knot(curve.knots[curve.degree + 1], 1);
        let raised = curve.raised(curve.degree + 2);
        let (one, two) = curve.split(middle);
        let reversed = curve.reversed();
        for other in [&with_knot, &raised, &one, &two, &reversed] {
            other.check().unwrap();
        }
        assert_eq!((one.domain(), two.domain()), ((first, middle), (middle, last)));
        near(one.points[one.points.len() - 1], curve.point(middle), 1e-12);
        near(two.points[0], curve.point(middle), 1e-12);
        for i in 0..=40 {
            let t = first + (last - first) * i as f64 / 40.0;
            let p = curve.point(t);
            near(with_knot.point(t), p, 1e-12);
            near(raised.point(t), p, 1e-9);
            near(if t <= middle { one.point(t) } else { two.point(t) }, p, 1e-12);
            near(reversed.point(first + last - t), p, 1e-11);
            near(curve.moved(&matrix).point(t), matrix.point(p), 1e-11);
        }
    }
}

#[test]
fn a_cut_right_beside_a_knot_takes_the_knot_along() {
    for curve in curves() {
        let (first, last) = curve.domain();
        for &knot in curve.knots.iter().filter(|&&knot| first < knot && knot < last) {
            for t in [knot.next_down(), knot, knot.next_up(), knot + 1e-14] {
                let (one, two) = curve.split(t);
                assert_eq!((one.domain(), two.domain()), ((first, t), (t, last)));
                for piece in [&one, &two] {
                    // Closer knots fall together when the parameters move or run the other way
                    let steps = piece.knots.windows(2).map(|pair| pair[1] - pair[0]);
                    assert!(steps.into_iter().all(|step| step == 0.0 || step > 1e-13), "{knot}: {:?}", piece.knots);
                    let knots = piece.knots.iter().map(|knot| knot + 100.0).collect();
                    Spline { knots, ..piece.clone() }.check().unwrap();
                    piece.reversed().check().unwrap();
                    let (from, to) = piece.domain();
                    for i in 0..=20 {
                        let t = from + (to - from) * f64::from(i) / 20.0;
                        near(piece.point(t), curve.point(t), 1e-12);
                    }
                }
            }
        }
    }
}

#[test]
fn work_on_the_points_keeps_the_surface() {
    let mut dice = Dice::new(4);
    for surface in surfaces() {
        surface.check().unwrap();
        let ((u0, u1), (v0, v1)) = (surface.domain_u(), surface.domain_v());
        let (cut_u, cut_v) = (dice.between(u0, u1), dice.between(v0, v1));
        let with_knots = surface.with_knot_u(cut_u, 1).with_knot_v(cut_v, 1);
        let raised = surface.raised(surface.degree_u + 1, surface.degree_v + 1);
        let (one, two) = surface.split_u(cut_u);
        let (three, four) = surface.split_v(cut_v);
        let (from_u, to_u) = ((u0 + cut_u) * 0.5, (u1 + cut_u) * 0.5);
        let piece = surface.piece((from_u, to_u), (cut_v, v1));
        for other in [&with_knots, &raised, &one, &two, &three, &four, &piece] {
            other.check().unwrap();
        }
        for i in 0..=12 {
            for j in 0..=12 {
                let (u, v) = (u0 + (u1 - u0) * i as f64 / 12.0, v0 + (v1 - v0) * j as f64 / 12.0);
                let p = surface.point(u, v);
                near(with_knots.point(u, v), p, 1e-11);
                near(raised.point(u, v), p, 1e-8);
                near(if u <= cut_u { one.point(u, v) } else { two.point(u, v) }, p, 1e-11);
                near(if v <= cut_v { three.point(u, v) } else { four.point(u, v) }, p, 1e-11);
                near(surface.reversed_u().point(u0 + u1 - u, v), p, 1e-10);
                near(surface.reversed_v().point(u, v0 + v1 - v), p, 1e-10);
                near(surface.swapped().point(v, u), p, 1e-12);
                near(surface.line_at_u(u).point(v), p, 1e-11);
                near(surface.line_at_v(v).point(u), p, 1e-11);
                if u >= from_u && u <= to_u && v >= cut_v {
                    near(piece.point(u, v), p, 1e-11);
                }
            }
        }
    }
}

#[test]
fn surface_derivatives_follow_the_points() {
    for surface in surfaces() {
        let ((u0, u1), (v0, v1)) = (surface.domain_u(), surface.domain_v());
        let h = 1e-5;
        for i in 0..9 {
            for j in 0..9 {
                let (u, v) = (u0 + (u1 - u0) * (i as f64 + 0.41) / 9.0, v0 + (v1 - v0) * (j as f64 + 0.43) / 9.0);
                let kink = |knots: &[f64], t: f64| knots.iter().any(|k| (k - t).abs() <= 2.0 * h);
                if kink(&surface.knots_u, u) || kink(&surface.knots_v, v) {
                    continue;
                }
                let d = surface.derivatives(u, v);
                let (left, right) = (surface.derivatives(u - h, v), surface.derivatives(u + h, v));
                let (below, above) = (surface.derivatives(u, v - h), surface.derivatives(u, v + h));
                let size = 1e-3 * (1.0 + d.uu.length() + d.uv.length() + d.vv.length());
                near((right.point - left.point) / (2.0 * h), d.u, size);
                near((above.point - below.point) / (2.0 * h), d.v, size);
                near((right.u - left.u) / (2.0 * h), d.uu, size);
                near((above.u - below.u) / (2.0 * h), d.uv, size);
                near((above.v - below.v) / (2.0 * h), d.vv, size);
                let normal = surface.normal(u, v).unwrap();
                assert!((normal.length() - 1.0).abs() < 1e-15 && normal.dot(d.u).abs() < 1e-12 * d.u.length());
            }
        }
    }
}

#[test]
fn arcs_are_exact() {
    let frame = Frame { origin: Vec3::new(1.0, 2.0, 3.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let circle = Curve::Circle { frame, radius: 5.0 };
    let ellipse = Curve::Ellipse { frame, major: 5.0, minor: 2.0 };
    for (start, end) in [(0.0, TAU), (0.3, 0.4), (-2.0, 1.0), (4.0, 0.5)] {
        for (curve, minor) in [(&circle, 5.0), (&ellipse, 2.0)] {
            let segment = Segment { curve: curve.clone(), start, end };
            let spline = segment.to_spline();
            spline.check().unwrap();
            let (first, last) = spline.domain();
            near(spline.point(first), curve.point(start), 1e-14);
            near(spline.point(last), curve.point(end), 1e-14);
            for i in 0..=100 {
                let local = spline.point(first + (last - first) * i as f64 / 100.0) - frame.origin;
                let (x, y) = (local.dot(frame.x) / 5.0, local.dot(frame.y) / minor);
                assert!((x.hypot(y) - 1.0).abs() < 1e-14 && local.dot(frame.z) == 0.0);
            }
        }
        let length = Segment { curve: circle.clone(), start, end }.to_spline();
        let (first, last) = length.domain();
        assert!((length.length(first, last) - 5.0 * (end - start).abs()).abs() < 1e-9);
    }
    let line =
        Segment { curve: Curve::Line { origin: Vec3::X, direction: Vec3::Y }, start: 3.0, end: -1.0 }.to_spline();
    near(line.point(line.domain().0), Vec3::new(1.0, 3.0, 0.0), 0.0);
    near(line.point(line.domain().1), Vec3::new(1.0, -1.0, 0.0), 0.0);
}

#[test]
fn curves_go_through_their_points() {
    let mut dice = Dice::new(5);
    for count in [2, 3, 4, 5, 20] {
        let points: Vec<Vec3> = (0..count).map(|i| Vec3::new(i as f64 * 4.0, 0.0, 0.0) + dice.point(2.0)).collect();
        for (start, end) in [(None, None), (Some(Vec3::Z * 3.0), None), (Some(Vec3::Y), Some(-Vec3::Z))] {
            let curve = Spline::through(&points, start, end).unwrap();
            curve.check().unwrap();
            let mut t = 0.0;
            for i in 0..count {
                if i > 0 {
                    t += (points[i] - points[i - 1]).length();
                }
                near(curve.point(t), points[i], 1e-11);
            }
            if let Some(start) = start {
                near(curve.derivatives(0.0)[1], start.unit().unwrap(), 1e-11);
            }
            if let Some(end) = end {
                near(curve.derivatives(t)[1], end, 1e-11);
            }
        }
    }
    // Four points without directions: the one curve of degree 3
    let points = [Vec3::ZERO, Vec3::X, Vec3::new(2.0, 1.0, 0.0), Vec3::new(3.0, 0.0, 5.0)];
    let curve = Spline::through(&points, None, None).unwrap();
    let thirds: Vec<Vec3> =
        [0.1, 1.5, 4.0].iter().map(|&t| (curve.derivatives(t + 1e-3)[2] - curve.derivatives(t)[2]) / 1e-3).collect();
    near(thirds[0], thirds[1], 1e-9);
    near(thirds[0], thirds[2], 1e-9);
    assert!(Spline::through(&[Vec3::X, Vec3::X], None, None).is_err());
}

#[test]
fn closed_curves_have_no_corner() {
    let points: Vec<Vec3> =
        (0..7).map(|i| Vec3::new((i as f64 * 0.9).cos() * 5.0, (i as f64 * 0.9).sin() * 3.0, (i % 2) as f64)).collect();
    let curve = Spline::through_closed(&points).unwrap();
    curve.check().unwrap();
    assert!(curve.is_closed());
    let (first, last) = curve.domain();
    let (start, end) = (curve.derivatives(first), curve.derivatives(last));
    for k in 0..3 {
        near(start[k], end[k], 1e-12);
    }
    let mut t = first;
    for i in 0..7 {
        near(curve.point(t), points[i], 1e-12);
        t += (points[(i + 1) % 7] - points[i]).length();
    }
}

#[test]
fn surfaces_go_through_their_curves() {
    let frame = |z: f64| Frame { origin: Vec3::Z * z, ..Frame::WORLD };
    let circle = |z: f64, radius: f64| {
        Segment { curve: Curve::Circle { frame: frame(z), radius }, start: 0.0, end: TAU }.to_spline()
    };
    let mut dice = Dice::new(6);
    let wavy: Vec<Vec3> = (0..9)
        .map(|i| Vec3::new((i as f64 * 0.7).cos() * 5.0, (i as f64 * 0.7).sin() * 5.0, 6.0) + dice.point(0.4))
        .collect();
    let curves = [circle(0.0, 5.0), circle(2.0, 6.0), Spline::through_closed(&wavy).unwrap(), circle(9.0, 2.0)];
    for (straight, start, end) in [(true, None, None), (false, None, None), (false, Some(Vec3::Z * 9.0), None)] {
        let surface = SplineSurface::through(&curves, straight, start, end).unwrap();
        surface.check().unwrap();
        assert!(surface.is_closed_u() && !surface.is_closed_v());
        let (v0, v1) = surface.domain_v();
        for (k, curve) in curves.iter().enumerate() {
            let (first, last) = curve.domain();
            // The place of each curve is one of the knots
            let v = if k == 0 {
                v0
            } else if k == 3 {
                v1
            } else {
                let p = curve.point(first);
                *surface
                    .knots_v
                    .iter()
                    .min_by(|a, b| {
                        (surface.point(0.0, **a) - p).length().total_cmp(&(surface.point(0.0, **b) - p).length())
                    })
                    .unwrap()
            };
            for i in 0..=30 {
                let share = i as f64 / 30.0;
                near(surface.point(share, v), curve.point(first + (last - first) * share), 1e-9);
            }
        }
        if start.is_some() {
            near(surface.derivatives(0.3, 0.0).v, Vec3::Z * 9.0, 1e-9);
        }
    }
    let ring: Vec<Spline> = (0..5)
        .map(|k| {
            let (sin, cos) = (TAU * k as f64 / 5.0).sin_cos();
            let out = Vec3::new(cos, sin, 0.0);
            let frame = Frame { origin: out * 10.0, x: out, y: Vec3::Z, z: out.cross(Vec3::Z) };
            Segment { curve: Curve::Circle { frame, radius: 1.0 + 0.2 * k as f64 }, start: 0.0, end: TAU }.to_spline()
        })
        .collect();
    let surface = SplineSurface::through_closed(&ring).unwrap();
    assert!(surface.is_closed_u() && surface.is_closed_v());
    near(surface.derivatives(0.4, 0.0).v, surface.derivatives(0.4, 1.0).v, 1e-9);
    near(surface.derivatives(0.4, 0.0).vv, surface.derivatives(0.4, 1.0).vv, 1e-7);
}

#[test]
fn round_and_straight_ways_are_exact() {
    let mut dice = Dice::new(7);
    let curve = dice.curve(3, true, false);
    let (first, last) = curve.domain();
    let axis = Frame::new(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 1.0, 4.0), Vec3::X).unwrap();
    let turned = SplineSurface::revolved(&curve, &axis, 0.0, 4.0);
    let moved = SplineSurface::extruded(&curve, Vec3::new(1.0, 2.0, 7.0));
    turned.check().unwrap();
    moved.check().unwrap();
    for i in 0..=20 {
        let v = first + (last - first) * i as f64 / 20.0;
        let p = curve.point(v);
        near(moved.point(v, 0.25), p + Vec3::new(1.0, 2.0, 7.0) * 0.25, 1e-12);
        near(turned.point(0.0, v), p, 1e-12);
        for k in 0..=12 {
            let q = turned.point(k as f64 / 3.0, v);
            let (a, b) = (p - axis.origin, q - axis.origin);
            assert!((a.dot(axis.z) - b.dot(axis.z)).abs() < 1e-12 && (a.length() - b.length()).abs() < 1e-12);
        }
        let (sin, cos) = 4f64.sin_cos();
        let local = axis.local(p);
        near(
            turned.point(4.0, v),
            axis.point(Vec3::new(local.x * cos - local.y * sin, local.x * sin + local.y * cos, local.z)),
            1e-11,
        );
    }
}

#[test]
fn a_box_touches_the_shape() {
    for curve in curves() {
        let (low, high) = curve.bounds();
        let (mut least, mut most) = (high, low);
        let (first, last) = curve.domain();
        for t in places(&curve.knots, (first, last), 20000) {
            (least, most) = super::net::grown(least, most, curve.point(t));
        }
        near(low, least, 1e-5);
        near(high, most, 1e-5);
        assert!(least.x >= low.x - 1e-9 && least.y >= low.y - 1e-9 && most.z <= high.z + 1e-9);
    }
    for surface in surfaces() {
        let (low, high) = surface.bounds();
        let (mut least, mut most) = (high, low);
        let ((u0, u1), (v0, v1)) = (surface.domain_u(), surface.domain_v());
        for u in places(&surface.knots_u, (u0, u1), 150) {
            for v in places(&surface.knots_v, (v0, v1), 150) {
                (least, most) = super::net::grown(least, most, surface.point(u, v));
            }
        }
        near(low, least, 0.02);
        near(high, most, 0.02);
        assert!(least.x >= low.x - 1e-6 && least.y >= low.y - 1e-6 && most.z <= high.z + 1e-6);
    }
}

#[test]
fn the_nearest_point_is_the_nearest_of_all() {
    let mut dice = Dice::new(8);
    for curve in curves() {
        let (first, last) = curve.domain();
        for _ in 0..6 {
            let p = curve.point(dice.between(first, last)) + dice.point(4.0);
            let t = curve.nearest(p);
            let distance = (curve.point(t) - p).length();
            let brute = (0..=3000)
                .map(|i| (curve.point(first + (last - first) * i as f64 / 3000.0) - p).length())
                .fold(f64::INFINITY, f64::min);
            assert!(distance <= brute + 1e-9 && distance > brute - 0.1, "{distance} {brute}");
            let all = curve.all_near(p, 100.0);
            assert!((curve.point(all[0]) - curve.point(t)).length() < 1e-6);
            // Every lowest place of a fine row of points is among them
            let row: Vec<f64> =
                places(&curve.knots, (first, last), 3000).iter().map(|&t| (curve.point(t) - p).length()).collect();
            let lowest = (0..row.len())
                .filter(|&i| (i == 0 || row[i] < row[i - 1]) && (i == row.len() - 1 || row[i] < row[i + 1]))
                .count();
            assert_eq!(all.len(), lowest, "degree {}", curve.degree);
        }
    }
    for surface in surfaces() {
        let ((u0, u1), (v0, v1)) = (surface.domain_u(), surface.domain_v());
        let finder = surface.finder();
        for _ in 0..4 {
            let (u, v) = (dice.between(u0, u1), dice.between(v0, v1));
            let on = finder.nearest(surface.point(u, v));
            assert!(on.distance.abs() < 1e-9);
            let p = surface.point(u, v) + dice.point(3.0);
            let foot = finder.nearest(p);
            let all = finder.all_near(p, 1000.0);
            assert!((all[0].distance.abs() - foot.distance.abs()).abs() < 1e-6, "{all:?} {foot:?}");
            // Every lowest place of a fine grid lies close to one of them
            let (us, vs) = (places(&surface.knots_u, (u0, u1), 80), places(&surface.knots_v, (v0, v1), 80));
            let grid: Vec<Vec<Vec3>> = us.iter().map(|&u| vs.iter().map(|&v| surface.point(u, v)).collect()).collect();
            let mut lowest = 0;
            for i in 0..us.len() {
                for j in 0..vs.len() {
                    let here = (grid[i][j] - p).length();
                    assert!(foot.distance.abs() <= here + 1e-9);
                    let around = |i: usize, count: usize| i.saturating_sub(1)..(i + 2).min(count);
                    if around(i, us.len())
                        .all(|k| around(j, vs.len()).all(|l| (k, l) == (i, j) || (grid[k][l] - p).length() > here))
                    {
                        lowest += 1;
                        let foot = surface.nearest_from(p, us[i], vs[j]);
                        assert_eq!(finder.nearest_from(p, us[i], vs[j]), foot);
                        assert!(
                            all.iter().any(|other| (surface.point(other.u, other.v) - surface.point(foot.u, foot.v))
                                .length()
                                < 1e-5),
                            "{foot:?} is not in {all:?}"
                        );
                    }
                }
            }
            assert!(lowest > 0 && all.len() <= lowest + 2, "{lowest} {}", all.len());
        }
    }
}

#[test]
fn facets_stay_close() {
    for distance in [0.1, 0.002] {
        for curve in curves() {
            let places = curve.facets(distance);
            for pair in places.windows(2) {
                let (a, b) = (curve.point(pair[0]), curve.point(pair[1]));
                for k in 1..8 {
                    let p = curve.point(pair[0] + (pair[1] - pair[0]) * k as f64 / 8.0);
                    let along = (b - a).unit().unwrap_or(Vec3::X);
                    assert!((p - a - along * (p - a).dot(along)).length() <= distance);
                }
            }
        }
    }
    for surface in surfaces() {
        let distance = 0.02;
        let (us, vs) = surface.facets(distance);
        for u in us.windows(2).step_by(3) {
            for v in vs.windows(2).step_by(3) {
                let corners = [
                    surface.point(u[0], v[0]),
                    surface.point(u[1], v[0]),
                    surface.point(u[0], v[1]),
                    surface.point(u[1], v[1]),
                ];
                for (a, b) in [(0.3, 0.3), (0.5, 0.5), (0.1, 0.6), (0.7, 0.2)] {
                    let flat = corners[0] * (1.0 - a - b) + corners[1] * a + corners[2] * b;
                    if a + b <= 1.0 {
                        let true_one = surface.point(u[0] + (u[1] - u[0]) * a, v[0] + (v[1] - v[0]) * b);
                        assert!((flat - true_one).length() <= distance, "{} {}", surface.degree_u, surface.degree_v);
                    }
                }
            }
        }
    }
}

#[test]
fn a_pole_has_a_normal() {
    // A half circle turned around its ends is a ball; both poles are edges that shrank to a point
    let half = Segment {
        curve: Curve::Circle { frame: Frame { origin: Vec3::ZERO, x: -Vec3::Z, y: Vec3::X, z: -Vec3::Y }, radius: 3.0 },
        start: 0.0,
        end: PI,
    }
    .to_spline();
    let ball = SplineSurface::revolved(&half, &Frame::WORLD, 0.0, TAU);
    ball.check().unwrap();
    for u in [0.0, 1.0, 5.0, TAU] {
        near(ball.normal(u, 0.0).unwrap(), -Vec3::Z, 1e-9);
        near(ball.normal(u, PI).unwrap(), Vec3::Z, 1e-9);
        near(ball.normal(u, FRAC_PI_2).unwrap() * 3.0, ball.point(u, FRAC_PI_2), 1e-12);
    }
    // The tip of a cone has none
    let side = Segment {
        curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::new(0.6, 0.0, 0.8) },
        start: 0.0,
        end: 5.0,
    }
    .to_spline();
    let cone = SplineSurface::revolved(&side, &Frame::WORLD, 0.0, TAU);
    assert!(cone.normal(1.0, 1.0).is_some());
    assert!((ball.nearest(Vec3::new(0.0, 0.0, 4.0)).distance - 1.0).abs() < 1e-12);
    assert!((ball.nearest(Vec3::new(0.5, 0.0, 0.0)).distance + 2.5).abs() < 1e-12);
    assert!((ball.nearest(Vec3::ZERO).distance + 3.0).abs() < 1e-9);
}

#[test]
fn a_cubic_surface_without_weights_is_that_with_equal_ones() {
    let height = |i: usize, j: usize| ((i * 7 + j * 3) % 5) as f64 * 0.8;
    let points = (0..30).map(|k| Vec3::new((k / 6) as f64 * 3.0, (k % 6) as f64 * 2.0, height(k / 6, k % 6))).collect();
    let plain = SplineSurface {
        degree_u: 3,
        degree_v: 3,
        knots_u: vec![0.0, 0.0, 0.0, 0.0, 1.5, 4.0, 4.0, 4.0, 4.0],
        knots_v: vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 5.0, 5.0, 5.0, 5.0],
        points,
        weights: Vec::new(),
    };
    plain.check().unwrap();
    let weighted = SplineSurface { weights: vec![2.0; 30], ..plain.clone() };
    for k in 0..99 {
        let (u, v) = ((k / 9) as f64 * 0.4, (k % 9) as f64 * 0.625);
        let (one, two) = (plain.derivatives(u, v), weighted.derivatives(u, v));
        near(one.point, two.point, 1e-12);
        near(one.u, two.u, 1e-12);
        near(one.v, two.v, 1e-12);
        near(one.uu, two.uu, 1e-11);
        near(one.uv, two.uv, 1e-11);
        near(one.vv, two.vv, 1e-11);
        near(plain.point(u, v), one.point, 0.0);
        near(plain.point_and_normal(u, v).0, one.point, 0.0);
        near(plain.normal(u, v).unwrap(), weighted.normal(u, v).unwrap(), 1e-12);
    }
}

/// Low degrees have loops of their own: the same surface with a higher degree goes through the same places.
#[test]
fn low_degrees_have_loops_of_their_own() {
    let arc = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 3.0 }, start: 0.2, end: 2.9 }.to_spline();
    let axis = Frame { origin: Vec3::X * 8.0, x: Vec3::X, y: -Vec3::Z, z: Vec3::Y };
    let low = SplineSurface::revolved(&arc, &axis, 0.0, 2.0);
    let high = SplineSurface::revolved(&arc.raised(5), &axis, 0.0, 2.0);
    for (u, v) in [(0.0, 0.0), (0.3, 0.4), (1.1, 0.9), (2.0, 1.0)] {
        let place = |surface: &SplineSurface| {
            let (first, last) = surface.domain_v();
            surface.derivatives(u, first + (last - first) * v)
        };
        let (a, b) = (place(&low), place(&high));
        for (a, b) in [(a.point, b.point), (a.u, b.u), (a.v, b.v), (a.uu, b.uu), (a.uv, b.uv), (a.vv, b.vv)] {
            assert!((a - b).length() < 1e-11 * (1.0 + a.length()), "{u} {v}: {a:?} {b:?}");
        }
    }
}
