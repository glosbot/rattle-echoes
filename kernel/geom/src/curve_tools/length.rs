// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lengths along a curve, and places at a length.

use crate::spline::curve::{GAUSS, HALVES};
use crate::{Curve, Segment};
use num::{Error, Result, root};
use std::f64::consts::FRAC_PI_2;

/// The integral of a smooth function, right to about 1e-11 of itself. `from` is not above `to`.
pub(crate) fn integral(function: &dyn Fn(f64) -> f64, from: f64, to: f64) -> f64 {
    let gauss = |from: f64, to: f64| {
        let (middle, half) = ((from + to) * 0.5, (to - from) * 0.5);
        GAUSS.iter().map(|&(x, w)| w * (function(middle - half * x) + function(middle + half * x))).sum::<f64>() * half
    };
    let mut waiting = vec![(from, to, gauss(from, to), 0)];
    let (mut sum, mut left) = (0.0, HALVES);
    while let Some((from, to, whole, depth)) = waiting.pop() {
        let middle = (from + to) * 0.5;
        let (one, two) = (gauss(from, middle), gauss(middle, to));
        if depth > 30 || left == 0 || (one + two - whole).abs() <= 1e-12 * (one + two).abs() + 1e-15 {
            sum += one + two;
        } else {
            left -= 1;
            waiting.push((middle, to, two, depth + 1));
            waiting.push((from, middle, one, depth + 1));
        }
    }
    sum
}

/// So many places at most are asked for at even lengths.
const MOST_PLACES: usize = 1_000_000;

/// The lengths from the start of a piece to several of its places, so that others are found quickly.
struct Ruler<'a> {
    segment: &'a Segment,
    /// Parameters from the start to the end, with the length up to each.
    marks: Vec<(f64, f64)>,
}

impl<'a> Ruler<'a> {
    fn new(segment: &'a Segment) -> Result<Ruler<'a>> {
        segment.checked()?;
        let (start, end) = (segment.start, segment.end);
        if !(start.is_finite() && end.is_finite()) {
            return Err(Error::refused("a piece of a curve without an end has no length"));
        }
        let mut stops = vec![start];
        if let Curve::Spline(spline) = &segment.curve {
            let (low, high) = (start.min(end), start.max(end));
            let mut inner: Vec<f64> = spline.knots.iter().copied().filter(|&t| t > low && t < high).collect();
            inner.dedup();
            if end < start {
                inner.reverse();
            }
            stops.extend(inner);
        }
        stops.push(end);
        let mut marks = vec![(start, 0.0)];
        for pair in stops.windows(2) {
            let part = Segment { curve: segment.curve.clone(), start: pair[0], end: pair[1] };
            marks.push((pair[1], marks[marks.len() - 1].1 + part.length()));
        }
        let long = marks[marks.len() - 1].1;
        if !(long > 1e-9 && long.is_finite()) {
            return Err(Error::refused("the curve has no length"));
        }
        Ok(Ruler { segment, marks })
    }

    fn whole(&self) -> f64 {
        self.marks[self.marks.len() - 1].1
    }

    /// The parameter where the length from the start is `length`, which lies between 0 and the whole.
    fn at(&self, length: f64) -> Result<f64> {
        let after = self.marks.partition_point(|mark| mark.1 < length).clamp(1, self.marks.len() - 1);
        let ((from, before), (to, behind)) = (self.marks[after - 1], self.marks[after]);
        if length <= before {
            return Ok(from);
        }
        if length >= behind {
            return Ok(to);
        }
        let sign = if to < from { -1.0 } else { 1.0 };
        let missing = |t: f64| {
            let part = Segment { curve: self.segment.curve.clone(), start: from, end: t };
            (before + part.length() - length, sign * self.segment.curve.derivatives(t)[1].length())
        };
        root(missing, from.min(to), from.max(to)).ok_or_else(|| Error::broken("no place at a length of a curve"))
    }
}

impl Segment {
    /// The parameter of the place that is reached after `length` millimetres along the piece, counted from its start; below
    /// 0 from its end backwards. Refused is a length that is longer than the piece, by more than 1e-9 mm.
    pub fn at_length(&self, length: f64) -> Result<f64> {
        let ruler = Ruler::new(self)?;
        let whole = ruler.whole();
        if !(length.abs() <= whole + 1e-9) {
            return Err(Error::refused(format!("the curve is only {whole} mm long")));
        }
        ruler.at(if length < 0.0 { whole + length } else { length })
    }

    /// `count` parameters at even lengths, the first at the start and the last at the end.
    pub fn evenly(&self, count: usize) -> Result<Vec<f64>> {
        self.checked()?;
        if count < 2 {
            return Err(Error::refused("evenly spaced places are two or more"));
        }
        if count > MOST_PLACES {
            return Err(Error::refused(format!("{count} places on a curve are more than a million")));
        }
        let ruler = Ruler::new(self)?;
        let step = ruler.whole() / (count - 1) as f64;
        (0..count).map(|i| if i + 1 == count { Ok(self.end) } else { ruler.at(step * i as f64) }).collect()
    }

    /// Parameters `step` millimetres of length apart, beginning at the start. The rest behind the last one is shorter than
    /// a step, so that the end is there only when it falls on a step.
    pub fn every(&self, step: f64) -> Result<Vec<f64>> {
        self.checked()?;
        let ruler = Ruler::new(self)?;
        let count = (ruler.whole() / step + 1e-9).floor();
        if !(step > 0.0 && count < 1e7) {
            return Err(Error::refused("the step along a curve is not above 0, or far too short"));
        }
        (0..=count as usize).map(|i| ruler.at((step * i as f64).min(ruler.whole()))).collect()
    }

    /// Parameters from the start to the end whose straight ways between neighbours lie within `distance` millimetres of the
    /// curve and turn by at most `angle` radians within a step. A corner of the curve gets a place, whatever its angle.
    pub fn polyline(&self, distance: f64, angle: f64) -> Result<Vec<f64>> {
        self.checked()?;
        if !(distance > 0.0 && angle > 0.0) {
            return Err(Error::refused("the distance and the angle of a line of points have to be above 0"));
        }
        // Finer than this a line of points has millions of places
        if distance < 1e-9 || angle < 1e-5 {
            let text =
                format!("a line of points with the distance {distance:e} mm and the angle {angle:e} is too fine");
            return Err(Error::refused(text));
        }
        let ruler = Ruler::new(self)?;
        let mut result = vec![self.start];
        for mark in ruler.marks.windows(2) {
            // A step that is too long is halved, so that symmetric curves get symmetric points
            let (first, last) = (mark[0].0, mark[1].0);
            // On a round curve no step is longer than a quarter turn, or the places looked at could all be the same
            let parts = match self.curve {
                Curve::Circle { .. } | Curve::Ellipse { .. } => ((last - first).abs() / FRAC_PI_2 - 1e-9).ceil(),
                _ => 1.0,
            };
            if parts > 1e6 {
                return Err(Error::refused("more than a million places on a curve"));
            }
            let stop = |i: usize| if i as f64 >= parts { last } else { first + (last - first) * i as f64 / parts };
            let steps = parts.max(1.0) as usize;
            let mut waiting: Vec<_> = (0..steps).rev().map(|i| (stop(i), stop(i + 1), 0)).collect();
            while let Some((from, to, depth)) = waiting.pop() {
                let inside = |share: f64| from + (to - from) * share;
                let ways: Vec<_> = (0..=8).map(|i| self.way_inside(from, to, i as f64 / 8.0)).collect();
                let turned: f64 = ways.windows(2).map(|w| w[0].cross(w[1]).length().atan2(w[0].dot(w[1]))).sum();
                let (a, b) = (self.curve.point(from), self.curve.point(to));
                let chord = b - a;
                let off = |share: f64| {
                    let away = self.curve.point(inside(share)) - a;
                    let along = (away.dot(chord) / chord.dot(chord).max(1e-300)).clamp(0.0, 1.0);
                    (away - chord * along).length()
                };
                let far = (1..16).map(|i| off(i as f64 / 16.0)).fold(0.0, f64::max);
                if depth < 40 && (far > distance || turned > angle) {
                    let middle = inside(0.5);
                    waiting.extend([(middle, to, depth + 1), (from, middle, depth + 1)]);
                    if result.len() > 1_000_000 {
                        return Err(Error::refused("more than a million places on a curve"));
                    }
                } else {
                    result.push(to);
                }
            }
        }
        Ok(result)
    }

    /// The derivative at a share of a step that ends at knots: always that of the piece inside the step.
    fn way_inside(&self, from: f64, to: f64, share: f64) -> num::Vec3 {
        let share = share.clamp(1e-9, 1.0 - 1e-9);
        self.curve.derivatives(from + (to - from) * share)[1]
    }
}
