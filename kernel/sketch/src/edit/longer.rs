// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves beyond their ends.

use super::piece::Run;
use geom::{Curve, Segment, Spline};
use num::{Error, Result, Vec3};
use std::sync::Arc;

impl Run {
    /// The curve beyond one end, over at most `reach` millimetres of a line and once around a circle or an ellipse. A
    /// spline of one piece, such as a conic, goes on as what it is, over as much of its parameter as it has. One of
    /// several pieces goes on over `reach` millimetres as [`with_parabola`] says. The first is the piece beyond the end,
    /// walked with a rising parameter; the second the curve with it, which has the same parameters as before.
    pub fn beyond(&self, last: bool, reach: f64) -> Result<(Segment, Curve)> {
        let Segment { curve, start, end } = &self.segment;
        let (curve, far) = match curve {
            Curve::Line { .. } => (curve.clone(), reach),
            Curve::Spline(spline) => {
                let grown = grown(spline, (*start, *end), last, reach)?;
                let domain = grown.domain();
                let far = if last { domain.1 - end } else { start - domain.0 };
                (Curve::Spline(Arc::new(grown)), far)
            }
            round => (round.clone(), self.room()),
        };
        let ends = if last { (*end, end + far) } else { (start - far, *start) };
        Ok((Segment { curve: curve.clone(), start: ends.0, end: ends.1 }, curve))
    }
}

/// The piece of a spline between two parameters, which goes on beyond one of its ends.
fn grown(spline: &Spline, (from, to): (f64, f64), last: bool, reach: f64) -> Result<Spline> {
    // Only a cut piece is certain to have a full knot at its end.
    let inside = if spline.domain() == (from, to) { spline.clone() } else { spline.piece(from, to) };
    let longer = |spline: &Spline| {
        let (first, end) = spline.domain();
        match spline.knots.iter().any(|&knot| knot > first && knot < end) {
            true => with_parabola(spline, reach),
            false => stretched(spline, end - first),
        }
    };
    if last {
        return longer(&inside);
    }
    let mut back = longer(&inside.reversed())?.reversed();
    // Walked back and forth, all parameters have grown by what was added.
    let shift = back.domain().1 - to;
    back.knots.iter_mut().for_each(|knot| *knot -= shift);
    Ok(back)
}

/// A spline with a parabola of `reach` millimetres along its last tangent. The parabola has its vertex in the end, and
/// there the same direction and curvature. The last polynomial piece of a spline of many short pieces would run away in
/// a wild curve, and the parabola never turns back.
fn with_parabola(spline: &Spline, reach: f64) -> Result<Spline> {
    let degree = spline.degree;
    let (_, end) = spline.domain();
    let [place, speed, bend] = Curve::Spline(Arc::new(spline.clone())).derivatives(end);
    let along = speed.unit().ok_or_else(|| Error::refused("a curve has no direction at its end"))?;
    let bend = bend - along * bend.dot(along);
    let far = reach / speed.length();
    // Its points in degree 2, and then in the degree of the spline.
    let ways = [Vec3::ZERO, speed * (far / 2.0), speed * far + bend * (far * far / 2.0)];
    let share = |i: usize| i as f64 / degree as f64;
    let point = |i: usize| match degree {
        1 => place + speed * (far * share(i)),
        _ => {
            // Of the pairs that a point of the degree n stands for, i (i - 1) lie at the end and 2 i (n - i) are mixed.
            let square = share(i) * (i as f64 - 1.0) / (degree as f64 - 1.0);
            place + ways[1] * (2.0 * (share(i) - square)) + ways[2] * square
        }
    };
    let count = spline.points.len();
    let mut knots = spline.knots.clone();
    let mut points = spline.points.clone();
    let mut weights = spline.weights.clone();
    // Without weights the speed is the same on both sides, so that the end itself needs no point of its own.
    let smooth = weights.is_empty() && degree > 1;
    knots.truncate(count + if smooth { degree - 1 } else { degree });
    points.truncate(if smooth { count - 1 } else { count });
    points.extend((1..=degree).map(point));
    if let Some(&own) = weights.last() {
        weights.extend(std::iter::repeat_n(own, degree));
    }
    knots.extend(std::iter::repeat_n(end + far, degree + 1));
    let longer = Spline { degree, knots, points, weights };
    longer.check().map_err(Error::broken)?;
    Ok(longer)
}

/// A spline of one polynomial piece, longer by `far` at its end: its points are worked out again for a knot that lies
/// farther away (blossoming; L. Ramshaw, "Blossoms are polar forms", 1989).
fn stretched(spline: &Spline, far: f64) -> Result<Spline> {
    let degree = spline.degree;
    let (first, end) = spline.domain();
    let weight = |i: usize| if spline.weights.is_empty() { 1.0 } else { spline.weights[i] };
    let net: Vec<(Vec3, f64)> = (0..=degree).map(|i| (spline.points[i] * weight(i), weight(i))).collect();
    let blossom = |places: &[f64]| {
        let mut net = net.clone();
        for (step, place) in places.iter().enumerate() {
            let share = (place - first) / (end - first);
            for i in 0..degree - step {
                let (a, b) = (net[i], net[i + 1]);
                net[i] = (a.0 * (1.0 - share) + b.0 * share, a.1 * (1.0 - share) + b.1 * share);
            }
        }
        net[0]
    };
    let mut knots = spline.knots.clone();
    let count = spline.points.len();
    knots.iter_mut().skip(count).for_each(|knot| *knot = end + far);
    let mut points = spline.points.clone();
    let mut weights: Vec<f64> = (0..count).map(weight).collect();
    for i in count - degree..count {
        let (point, own) = blossom(&knots[i + 1..=i + degree]);
        if !(own > 1e-6) {
            return Err(Error::refused("a curve runs away beyond its end"));
        }
        points[i] = point / own;
        weights[i] = own;
    }
    if spline.weights.is_empty() {
        weights.clear();
    }
    let longer = Spline { degree, knots, points, weights };
    longer.check().map_err(Error::broken)?;
    Ok(longer)
}
