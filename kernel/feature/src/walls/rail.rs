// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The way along an edge, and past its ends.

use super::{LOOKS, SAME};
use geom::{Curve, Segment, angle_near};
use num::Vec3;

/// The curve of an edge. Lines, circles and ellipses go on by themselves, a spline goes straight on at its ends: only
/// the planes across it are needed there.
#[derive(Clone, Copy)]
pub(super) struct Rail<'a> {
    pub curve: &'a Segment,
}

impl Rail<'_> {
    /// Parameters from the first to the last one, in equal steps.
    pub fn looks(&self) -> impl Iterator<Item = f64> + use<> {
        let (start, end) = (self.curve.start, self.curve.end);
        (0..=LOOKS).map(move |i| start + (end - start) * i as f64 / LOOKS as f64)
    }

    /// The place at a parameter and its first two derivatives.
    fn derivatives(&self, t: f64) -> [Vec3; 3] {
        let Curve::Spline(spline) = &self.curve.curve else { return self.curve.curve.derivatives(t) };
        let (low, high) = spline.domain();
        let end = t.clamp(low, high);
        let [place, way, bend] = spline.derivatives(end);
        if t == end { [place, way, bend] } else { [place + way * (t - end), way, Vec3::ZERO] }
    }

    /// Is the curve itself there, not only a line that goes on from its end?
    pub fn holds(&self, t: f64) -> bool {
        let Curve::Spline(spline) = &self.curve.curve else { return true };
        let (low, high) = spline.domain();
        (low..=high).contains(&t)
    }

    /// The place at a parameter and the direction in which the parameter grows. `None` where the curve stands still.
    pub fn at(&self, t: f64) -> Option<(Vec3, Vec3)> {
        let [place, way, _] = self.derivatives(t);
        Some((place, way.unit()?))
    }

    /// The largest angle by which the direction jumps on the way. The curve of an edge that a body found runs in pieces
    /// whose directions differ by a ten millionth or so.
    pub fn kink(&self) -> f64 {
        let Curve::Spline(spline) = &self.curve.curve else { return 0.0 };
        let (low, high) = (self.curve.start.min(self.curve.end), self.curve.start.max(self.curve.end));
        let mut largest = 0.0f64;
        for knot in spline.knots.windows(2).map(|pair| pair[1]).filter(|knot| *knot > low && *knot < high) {
            let hair = 1e-9 * (high - low);
            let way = |t: f64| spline.derivatives(t)[1].unit();
            if let (Some(before), Some(after)) = (way(knot - hair), way(knot + hair)) {
                largest = largest.max(before.cross(after).length());
            }
        }
        largest
    }

    /// The parameter whose plane across the curve holds a point, the one that is reached from `near`.
    pub fn beside(&self, point: Vec3, near: f64) -> Option<f64> {
        match &self.curve.curve {
            Curve::Line { .. } => return Some(self.curve.curve.nearest(point)),
            Curve::Circle { .. } => return Some(angle_near(self.curve.curve.nearest(point), near)),
            _ => {}
        }
        let mut t = near;
        for _ in 0..50 {
            let [place, way, bend] = self.derivatives(t);
            let away = point - place;
            let square = way.dot(way);
            // On the inner side of a bend, beyond its centre, the way back would lead to the far side
            let slope = (square - away.dot(bend)).max(0.1 * square);
            let step = away.dot(way) / slope;
            if !step.is_finite() {
                return None;
            }
            t += step;
            if step.abs() * square.sqrt() < 1e-3 * SAME {
                return Some(t);
            }
        }
        None
    }
}
