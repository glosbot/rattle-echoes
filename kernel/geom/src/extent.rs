// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The box and the size of pieces of curves and surfaces.

use crate::spline::{basis::span, curve::GAUSS};
use crate::{Curve, Frame, Segment, SplineSurface, Surface, ellipse};
use num::Vec3;
use std::f64::consts::{PI, TAU};

/// The smallest and the largest number that were put in.
#[derive(Clone, Copy)]
struct Range(f64, f64);

impl Range {
    const EMPTY: Range = Range(f64::INFINITY, f64::NEG_INFINITY);

    fn put(&mut self, value: f64) {
        *self = Range(self.0.min(value), self.1.max(value));
    }
}

/// A range of a spline surface, from the smaller to the larger end: it ends at its knots, and so does the range.
fn within((first, last): (f64, f64), (a, b): (f64, f64)) -> (f64, f64) {
    let inside = |t: f64| t.max(first).min(last);
    sorted(inside(a), inside(b))
}

/// Lower end first.
fn sorted(a: f64, b: f64) -> (f64, f64) {
    if a <= b { (a, b) } else { (b, a) }
}

/// Both ends of a piece, and those of the angles t and t + π that lie in it.
fn turning_points(t: f64, from: f64, to: f64) -> impl Iterator<Item = f64> {
    let (low, high) = sorted(from, to);
    let inside = move |t: f64| Some(low + (t - low).rem_euclid(TAU)).filter(|t| *t < high);
    [Some(from), Some(to), inside(t), inside(t + PI)].into_iter().flatten()
}

fn corners(ranges: [Range; 3]) -> (Vec3, Vec3) {
    let [x, y, z] = ranges;
    (Vec3::new(x.0, y.0, z.0), Vec3::new(x.1, y.1, z.1))
}

impl Segment {
    /// The smallest and the largest coordinates of the piece. The box of a spline can be 1e-9 mm too small.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let (frame, a, b) = match &self.curve {
            Curve::Line { .. } => {
                let (p, q) = (self.start_point(), self.end_point());
                return (
                    Vec3::new(p.x.min(q.x), p.y.min(q.y), p.z.min(q.z)),
                    Vec3::new(p.x.max(q.x), p.y.max(q.y), p.z.max(q.z)),
                );
            }
            Curve::Circle { frame, radius } => (frame, *radius, *radius),
            Curve::Ellipse { frame, major, minor } => (frame, *major, *minor),
            Curve::Spline(spline) => {
                let (low, high) = sorted(self.start, self.end);
                return if (low, high) == spline.domain() {
                    spline.bounds()
                } else if low < high {
                    spline.piece(low, high).bounds()
                } else {
                    (self.start_point(), self.start_point())
                };
            }
        };
        corners([|p: Vec3| p.x, |p: Vec3| p.y, |p: Vec3| p.z].map(|pick| {
            let mut range = Range::EMPTY;
            for t in turning_points((b * pick(frame.y)).atan2(a * pick(frame.x)), self.start, self.end) {
                range.put(pick(self.curve.point(t)));
            }
            range
        }))
    }

    /// How long the piece is, in millimetres; never below 0, whichever way it runs.
    pub fn length(&self) -> f64 {
        match &self.curve {
            Curve::Line { .. } => (self.end - self.start).abs(),
            Curve::Circle { radius, .. } => radius * (self.end - self.start).abs(),
            Curve::Ellipse { major, minor, .. } => ellipse::length(*major, *minor, self.start, self.end).abs(),
            Curve::Spline(spline) => spline.length(self.start, self.end),
        }
    }
}

impl Surface {
    /// The smallest and the largest coordinates of the piece between two u and two v. The box of a spline surface can
    /// be 1e-6 mm too small.
    pub fn bounds(&self, u: (f64, f64), v: (f64, f64)) -> (Vec3, Vec3) {
        let picks = [|p: Vec3| p.x, |p: Vec3| p.y, |p: Vec3| p.z];
        let (frame, round) = match self {
            Surface::Plane { .. } => {
                return corners(picks.map(|pick| {
                    let mut range = Range::EMPTY;
                    for (u, v) in [(u.0, v.0), (u.0, v.1), (u.1, v.0), (u.1, v.1)] {
                        range.put(pick(self.point(u, v)));
                    }
                    range
                }));
            }
            Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => (frame, false),
            Surface::Sphere { frame, .. } | Surface::Torus { frame, .. } => (frame, true),
            Surface::Spline(surface) => {
                let (width, height) = (within(surface.domain_u(), u), within(surface.domain_v(), v));
                return if (width, height) == (surface.domain_u(), surface.domain_v()) {
                    surface.bounds()
                } else if width.0 == width.1 {
                    self.line_at_u(width.0, (height.0, height.1)).bounds()
                } else if height.0 == height.1 {
                    let point = self.point(width.0, height.0);
                    self.line_at_v(height.0, width).map_or((point, point), |line| line.bounds())
                } else {
                    surface.piece(width, height).bounds()
                };
            }
        };
        corners(picks.map(|pick| {
            // How far the direction u leads along this coordinate. For each v the extremes lie at its extremes.
            let mut reach = Range::EMPTY;
            for u in turning_points(pick(frame.y).atan2(pick(frame.x)), u.0, u.1) {
                reach.put(along(frame, u, pick));
            }
            let mut range = Range::EMPTY;
            for out in [reach.0, reach.1] {
                let mut put = |v: f64| {
                    let (radius, height) = self.outline(v);
                    range.put(pick(frame.origin) + radius * out + height * pick(frame.z));
                };
                if round {
                    turning_points(pick(frame.z).atan2(out), v.0, v.1).for_each(put);
                } else {
                    put(v.0);
                    put(v.1);
                }
            }
            range
        }))
    }

    /// The area of the piece between two u and two v.
    pub fn area(&self, u: (f64, f64), v: (f64, f64)) -> f64 {
        let width = (u.1 - u.0).abs();
        let (low, high) = sorted(v.0, v.1);
        match self {
            Surface::Plane { .. } => width * (high - low),
            Surface::Cylinder { radius, .. } => width * radius * (high - low),
            Surface::Cone { radius, half_angle, .. } => {
                let slope = half_angle.tan();
                let strip = |low: f64, high: f64| ((radius + slope * (low + high) / 2.0) * (high - low)).abs();
                let tip = (-radius / slope).clamp(low, high);
                width * (strip(low, tip) + strip(tip, high)) / half_angle.cos()
            }
            Surface::Sphere { radius, .. } => width * radius * radius * sine_step(low, high).abs(),
            Surface::Torus { major, minor, .. } => {
                let strip = |low: f64, high: f64| (major * (high - low) + minor * sine_step(low, high)).abs();
                if minor <= major {
                    return width * minor * strip(low, high);
                }
                // The tube crosses the axis at the angles ± across.
                let across = (-major / minor).acos();
                let (mut sum, mut from) = (0.0, low);
                while from < high {
                    let next = [across, TAU - across].map(|t| from + (t - from).rem_euclid(TAU));
                    let next = next.into_iter().filter(|t| *t > from).fold(high, f64::min);
                    sum += strip(from, next);
                    from = next;
                }
                width * minor * sum
            }
            Surface::Spline(surface) => surface.area(within(surface.domain_u(), u), within(surface.domain_v(), v)),
        }
    }

    /// Distance from the axis and height at v, for the surfaces that turn around z.
    pub(crate) fn outline(&self, v: f64) -> (f64, f64) {
        match self {
            Surface::Cylinder { radius, .. } => (*radius, v),
            Surface::Cone { radius, half_angle, .. } => (radius + v * half_angle.tan(), v),
            Surface::Sphere { radius, .. } => (radius * v.cos(), radius * v.sin()),
            Surface::Torus { major, minor, .. } => (major + minor * v.cos(), minor * v.sin()),
            Surface::Plane { .. } | Surface::Spline(_) => unreachable!("it does not turn around an axis"),
        }
    }
}

impl SplineSurface {
    /// The area between two u and two v, each first below second, right to about 1e-10 of itself.
    fn area(&self, u: (f64, f64), v: (f64, f64)) -> f64 {
        let places = |knots: &[f64], (low, high): (f64, f64)| {
            let mut result = vec![low];
            result.extend(knots.iter().filter(|&&knot| low < knot && knot < high));
            result.push(high);
            result.dedup();
            result
        };
        let (us, vs) = (places(&self.knots_u, u), places(&self.knots_v, v));
        let cells = us.windows(2).flat_map(|u| vs.windows(2).map(move |v| ((u[0], u[1]), (v[0], v[1]))));
        let mut waiting: Vec<_> = cells.map(|(u, v)| (u, v, self.area_of_cell(u, v), 0)).collect();
        let close = 1e-11 * waiting.iter().map(|cell| cell.2).sum::<f64>();
        // Where the rounding of points far away is more than `close`, dividing would not end
        let (mut sum, mut left) = (0.0, 20_000 + 64 * waiting.len());
        while let Some((u, v, whole, depth)) = waiting.pop() {
            let halves = |(low, high): (f64, f64)| [(low, (low + high) / 2.0), ((low + high) / 2.0, high)];
            let quarters = halves(u).map(|u| halves(v).map(|v| (u, v, self.area_of_cell(u, v), depth + 1)));
            let finer: f64 = quarters.iter().flatten().map(|cell| cell.2).sum();
            // Beside a pole and where the surface turns over, the rule closes in slowly.
            if (finer - whole).abs() <= close || depth == 10 || left == 0 {
                sum += finer;
            } else {
                left -= 1;
                waiting.extend(quarters.into_iter().flatten());
            }
        }
        sum
    }

    /// Gauss' rule in both directions, inside one step of the knots.
    fn area_of_cell(&self, u: (f64, f64), v: (f64, f64)) -> f64 {
        let (half_u, half_v) = ((u.1 - u.0) / 2.0, (v.1 - v.0) / 2.0);
        let (middle_u, middle_v) = (u.0 + half_u, v.0 + half_v);
        let (span_u, span_v) =
            (span(&self.knots_u, self.degree_u, middle_u), span(&self.knots_v, self.degree_v, middle_v));
        let places = || GAUSS.iter().flat_map(|&(x, weight)| [(-x, weight), (x, weight)]);
        let mut sum = 0.0;
        for (x, one) in places() {
            for (y, two) in places() {
                let d = self.derivatives_in(span_u, span_v, middle_u + half_u * x, middle_v + half_v * y);
                sum += one * two * d.u.cross(d.v).length();
            }
        }
        sum * half_u * half_v
    }
}

fn along(frame: &Frame, u: f64, pick: fn(Vec3) -> f64) -> f64 {
    pick(frame.x) * u.cos() + pick(frame.y) * u.sin()
}

/// sin(high) - sin(low), with all digits also for a narrow piece.
fn sine_step(low: f64, high: f64) -> f64 {
    2.0 * ((high - low) / 2.0).sin() * ((high + low) / 2.0).cos()
}
