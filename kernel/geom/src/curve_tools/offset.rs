// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves beside a curve.

use super::bend::rising;
use super::follow;
use crate::{Curve, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::PI;
use std::sync::Arc;

impl Segment {
    /// The curve `distance` millimetres beside this one: every point moves square to the curve and to `normal`, to the
    /// right of the walk when one looks against `normal`; with a distance below 0 to the left. For a flat curve `normal` is
    /// that of its plane; a curve in space keeps its height along `normal` wherever it is level.
    ///
    /// Lines, and circles around `normal`, are exact. Everything else becomes a spline that lies within `limit`
    /// millimetres of the true curve, compared at 15 places between two knots. It is walked in the same direction and
    /// has the same parameters; a line and a circle keep theirs.
    ///
    /// Refused: where the curve bends more tightly than the distance, because the new one would turn back there, a curve
    /// with a corner, and one that runs along `normal`. The new curve can cross itself all the same, where two far ends
    /// come closer than twice the distance.
    pub fn offset(&self, normal: Vec3, distance: f64, limit: f64) -> Result<Segment> {
        self.checked()?;
        let normal = normal.unit().ok_or_else(|| Error::refused("the normal of the offset has no direction"))?;
        if !distance.is_finite() {
            return Err(Error::refused("the distance is not a number"));
        }
        if !(self.start.is_finite() && self.end.is_finite() && self.start != self.end) {
            return Err(Error::refused("a curve without a length has nothing beside it"));
        }
        let side = distance * if self.end < self.start { -1.0 } else { 1.0 };
        let along = || Error::refused("the curve runs along the normal, so that no side is beside it");
        match &self.curve {
            Curve::Line { origin, direction } => {
                let across = direction.cross(normal);
                let way = across.unit().filter(|_| across.length() > 1e-9).ok_or_else(along)?;
                let curve = Curve::Line { origin: *origin + way * side, direction: *direction };
                return Ok(Segment { curve, ..self.clone() });
            }
            Curve::Circle { frame, radius } if frame.z.cross(normal).length() < 1e-12 => {
                let radius = radius + side * frame.z.dot(normal).signum();
                if radius <= 1e-9 {
                    return Err(Error::refused("the circle has a smaller radius than the distance"));
                }
                return Ok(Segment { curve: Curve::Circle { frame: *frame, radius }, ..self.clone() });
            }
            _ => {}
        }
        let (low, high) = (self.start.min(self.end), self.start.max(self.end));
        let stops = match &self.curve {
            Curve::Spline(spline) => {
                let mut stops = vec![low];
                stops.extend(spline.knots.iter().filter(|&&t| t > low && t < high));
                stops.push(high);
                stops.dedup();
                stops
            }
            _ => {
                let parts = ((high - low) / (PI / 4.0)).ceil();
                (0..=parts as usize).map(|i| low + (high - low) * i as f64 / parts).collect()
            }
        };
        for &t in &stops[1..stops.len() - 1] {
            let (before, after) = (rising(&self.curve, t, true, 1), rising(&self.curve, t, false, 1));
            if before[1].cross(after[1]).length().atan2(before[1].dot(after[1])) > 1e-6 {
                return Err(Error::refused(format!("the curve has a corner at the parameter {t}: cut it there")));
            }
        }
        let function = |t: f64, before: bool| {
            let d = rising(&self.curve, t, before, 3);
            let (one, two, three) = (d[1], d[2], d[3]);
            // The way beside the curve is across / |across|
            let (across, turn, more) = (one.cross(normal), two.cross(normal), three.cross(normal));
            let long = across.length();
            if long <= 1e-9 * one.length() || long == 0.0 {
                return Err(along());
            }
            let way = across / long;
            let grows = way.dot(turn);
            let first = (turn - way * grows) / long;
            let second = (more - first * grows - way * (first.dot(turn) + way.dot(more)) - first * grows) / long;
            let result = [d[0] + way * side, one + first * side, two + second * side];
            if result[1].dot(one) <= 1e-6 * one.dot(one) {
                return Err(Error::refused(format!(
                    "at the parameter {t} the curve bends more tightly than the distance {distance}"
                )));
            }
            Ok(result)
        };
        // Where it bends most, which a few places between two knots could miss
        for place in self.special_places()? {
            function(place.at, false)?;
        }
        let curve = Curve::Spline(Arc::new(follow(&function, &stops, limit)?));
        Ok(Segment { curve, ..self.clone() })
    }
}
