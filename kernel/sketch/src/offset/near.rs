// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a point lies beside curves: how far away, on which side, and inside of which loop.

use super::left;
use geom::{Curve, Segment};
use num::Vec3;
use std::f64::consts::TAU;

/// So many places between two knots, or in an eighth of a turn, are asked for the nearest ones.
const LOOKS: usize = 16;

/// A box around a curve.
#[derive(Clone, Copy)]
pub(super) struct Reach {
    low: Vec3,
    high: Vec3,
}

impl Reach {
    pub fn of(segment: &Segment) -> Reach {
        let points = segment.to_spline().points;
        let (mut low, mut high) = (points[0], points[0]);
        for p in points {
            low = Vec3::new(low.x.min(p.x), low.y.min(p.y), 0.0);
            high = Vec3::new(high.x.max(p.x), high.y.max(p.y), 0.0);
        }
        Reach { low, high }
    }

    /// Around one point.
    pub fn at(p: Vec3) -> Reach {
        Reach { low: p, high: p }
    }

    pub fn with(self, other: Reach) -> Reach {
        let (a, b, c, d) = (self.low, other.low, self.high, other.high);
        let low = Vec3::new(a.x.min(b.x), a.y.min(b.y), 0.0);
        Reach { low, high: Vec3::new(c.x.max(d.x), c.y.max(d.y), 0.0) }
    }

    /// No place of the curve is nearer than this.
    pub fn distance(&self, p: Vec3) -> f64 {
        let beyond = |p: f64, low: f64, high: f64| (low - p).max(p - high).max(0.0);
        beyond(p.x, self.low.x, self.high.x).hypot(beyond(p.y, self.low.y, self.high.y))
    }
}

/// The direction of the walk at a parameter, with length 1.
pub(super) fn way_at(segment: &Segment, t: f64) -> Option<Vec3> {
    segment.curve.tangent(t).map(|way| if segment.end < segment.start { -way } else { way })
}

/// How often a loop goes counter-clockwise around a point that does not lie on it.
pub(super) fn rounds(border: &[Segment], p: Vec3) -> i64 {
    let mut angle = 0.0;
    let mut last = border[border.len() - 1].end_point() - p;
    let mut turn_to = |to: Vec3| {
        angle += last.cross(to).z.atan2(last.dot(to));
        last = to;
    };
    for segment in border {
        turn_to(segment.start_point() - p);
        if let Curve::Line { .. } = segment.curve {
            turn_to(segment.end_point() - p);
            continue;
        }
        // No step may go half around the point, so each is at most half as long as the way to the point.
        let fastest = fastest(segment);
        let (mut t, way) = (segment.start, (segment.end - segment.start).signum());
        while t != segment.end {
            let away = (segment.curve.point(t) - p).length();
            let step = (away / (2.0 * fastest)).max((segment.end - segment.start).abs() * 1e-9);
            let next = t + way * step;
            t = if (segment.end - next) * way <= 0.0 { segment.end } else { next };
            turn_to(segment.curve.point(t) - p);
        }
    }
    (angle / TAU).round() as i64
}

/// A bound for the length of the first derivative.
fn fastest(segment: &Segment) -> f64 {
    match &segment.curve {
        Curve::Line { .. } => 1.0,
        Curve::Circle { radius, .. } => *radius,
        Curve::Ellipse { major, .. } => *major,
        Curve::Spline(spline) => {
            let n = spline.degree;
            let step = |i: usize| {
                let width = spline.knots[i + n + 1] - spline.knots[i + 1];
                let step = (spline.points[i + 1] - spline.points[i]).length() * n as f64;
                if width > 0.0 { step / width } else { 0.0 }
            };
            let most = (0..spline.points.len() - 1).map(step).fold(f64::MIN_POSITIVE, f64::max);
            let (low, high) =
                spline.weights.iter().fold((f64::INFINITY, 0f64), |(low, high), &w| (low.min(w), high.max(w)));
            if spline.weights.is_empty() { most } else { most * (high / low) * (high / low) }
        }
    }
}

/// All places of a smooth curve from which every way along it leads away from a point, so that the curve stands at a
/// right angle to the line to the point: how far away each is, positive when the point lies to the left of the walk. An
/// end counts only when it stands at a right angle too.
pub(super) fn feet(segment: &Segment, p: Vec3) -> Vec<f64> {
    let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
    let foot = |t: f64| {
        let away = p - segment.curve.point(t);
        way_at(segment, t).map(|way| if left(way).dot(away) < 0.0 { -away.length() } else { away.length() })
    };
    match &segment.curve {
        Curve::Line { .. } => {
            let t = segment.curve.nearest(p);
            if low <= t && t <= high { foot(t).into_iter().collect() } else { Vec::new() }
        }
        Curve::Circle { .. } => {
            let t = low + (segment.curve.nearest(p) - low).rem_euclid(TAU);
            if t <= high { foot(t).into_iter().collect() } else { Vec::new() }
        }
        curve => {
            // Above 0 where the curve leads away from the point.
            let away = |t: f64| {
                let [point, way, _] = curve.derivatives(t);
                (point - p).dot(way)
            };
            let mut stops = vec![low];
            match curve {
                Curve::Spline(spline) => stops.extend(spline.knots.iter().copied().filter(|&t| t > low && t < high)),
                _ => stops.extend((1..).map(|i| low + TAU / 8.0 * f64::from(i)).take_while(|&t| t < high)),
            }
            stops.push(high);
            stops.dedup();
            let mut found = Vec::new();
            let mut before = (low, away(low));
            for ends in stops.windows(2) {
                for i in 1..=LOOKS {
                    let t = if i == LOOKS { ends[1] } else { ends[0] + (ends[1] - ends[0]) * i as f64 / LOOKS as f64 };
                    let here = (t, away(t));
                    if before.1 <= 0.0 && here.1 > 0.0 {
                        let (mut a, mut b) = (before.0, here.0);
                        for _ in 0..200 {
                            let middle = (a + b) / 2.0;
                            if middle <= a || middle >= b {
                                break;
                            }
                            if away(middle) <= 0.0 { a = middle } else { b = middle }
                        }
                        found.extend(foot(a));
                    }
                    before = here;
                }
            }
            found
        }
    }
}
