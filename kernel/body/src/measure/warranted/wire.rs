// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves as thin wires: length, centre and moments with a largest error.

use super::cell::TEN;
use super::cheb::{ELLIPSES, between};
use super::number::{Mass, Sums};
use super::trail::Rail;
use geom::{Curve, Segment};
use num::{Error, Result, Vec3};

/// A step is halved no more often than this.
const HALVINGS: u32 = 14;

/// The error of one step as a part of its length at which it is not halved again.
const GOAL: f64 = 1e-14;

/// The length of curves, the centre of a thin wire along them and its moments of inertia, each with a largest error.
/// `amount` is the length in mm. Curves that lie on each other count twice.
///
/// Refused without a curve, and for curves without a length. A spline that stands still in a point, as at a cusp, has a
/// larger error there, which is still a bound.
pub fn warranted_curves<'a>(curves: impl IntoIterator<Item = &'a Segment>) -> Result<Mass> {
    let curves: Vec<&Segment> = curves.into_iter().collect();
    let Some(first) = curves.first() else { return Err(Error::refused("there is no curve to measure")) };
    if curves.iter().any(|curve| !(curve.start.is_finite() && curve.end.is_finite())) {
        return Err(Error::argument("a curve ends at a parameter that is no finite number"));
    }
    let base = first.start_point();
    if !base.is_finite() {
        return Err(Error::argument("a curve has a place that is not finite"));
    }
    let mut sum = Sums::default();
    for curve in curves {
        let rail = Rail::new(curve, base);
        for [from, to] in rail.steps(false) {
            step(&rail, [from.min(to), from.max(to)], base, 0, &mut sum);
        }
    }
    sum.mass(base)
}

fn step(rail: &Rail, ends: [f64; 2], base: Vec3, halvings: u32, sum: &mut Sums) {
    let half = 0.5 * (ends[1] - ends[0]);
    if half <= 0.0 {
        return;
    }
    let middle = rail.at(ends, 0.5 * (ends[0] + ends[1])).length();
    let speed = rail.slope(ends, 0.5 * (ends[0] + ends[1])).length();
    let even = !matches!(rail.segment.curve, Curve::Spline(_) | Curve::Ellipse { .. });
    // How fast it runs and how far from the base it is, on an ellipse around the step; and whether the speed is smooth
    // there: s·s keeps a real part above 0 where the slope s changes by less than 0.4 of itself.
    let bound = |radius: f64| {
        let [moves, fast] = rail.moves(ends, radius);
        let turns = half * super::cheb::wide(radius) * rail.bends(ends, radius);
        (if even { speed } else { fast.min(speed + turns) }, middle + moves, even || turns < 0.4 * speed)
    };
    let (fast, far, _) = bound(1.0);
    let (mut off, mut place) = (4.0 * fast * half, far);
    for radius in ELLIPSES {
        let (fast, far, smooth) = bound(radius);
        let rest = 64.0 / 15.0 * radius.powi(-20) / (1.0 - 1.0 / (radius * radius));
        if smooth && rest * fast * half * far.max(place) < off * place {
            (off, place) = (rest * fast * half, far);
        }
    }
    if off > GOAL * speed.max(1e-3 * fast) * half && halvings < HALVINGS {
        let middle = 0.5 * (ends[0] + ends[1]);
        step(rail, [ends[0], middle], base, halvings + 1, sum);
        step(rail, [middle, ends[1]], base, halvings + 1, sum);
        return;
    }
    let mut one = Sums::default();
    for (t, weight) in TEN {
        let t = between(ends[0], ends[1], t);
        one.put(weight * half * rail.slope(ends, t).length(), rail.at(ends, t));
    }
    let blur = 2e-15 * (base.length() + far);
    for i in 0..3 {
        let (power, more) = (i as i32, i as f64);
        one.off[i] = off * place.powi(power)
            + one.amount * (1e-14 * far.powi(power) + more * blur * far.powi((power - 1).max(0)));
    }
    // Two differences of coordinates that were rounded.
    one.off[0] += if matches!(rail.segment.curve, Curve::Spline(_)) { blur } else { 0.0 };
    sum.add(&one, 1.0);
}
