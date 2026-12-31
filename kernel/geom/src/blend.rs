// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One curve that joins the ends of two others smoothly.

use crate::{CurveEnd, Segment, Spline};
use num::{Error, Result, Vec3};

/// How a joining curve goes on from the curve that it joins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Smooth {
    /// In the same direction (G1). The bend may jump.
    Direction,
    /// In the same direction and with the same bend (G2): light that slides over the joint shows no break.
    Bend,
}

/// Two ends nearer to each other than this, in millimetres, are joined already.
const TOUCH: f64 = 1e-9;
/// The curve may not run slower anywhere than this part of its mean speed: there it would stop, and turn round or have a
/// corner.
const SLOWEST: f64 = 1e-4;
/// In how many places the speed is looked at, before the slowest one is closed in on.
const LOOKS: usize = 256;

/// The curve from one end of a curve to one end of another; `true` names the end of a segment, `false` its start. Both
/// curves stay as they are, and seen from the new curve they go on beyond its ends.
///
/// It is one polynomial piece: of degree 3 with the same directions, 5 with the same bends at both ends, 4 with one of
/// each. Its parameter runs from 0 to the distance of the two ends.
///
/// `pull` says for each end how long the curve follows the direction there, above 0. It is the speed at the end, as a
/// part of the speed that a straight way between the ends has. So with 1 the curve between two pieces of one line is that
/// line at an even speed. Between arcs and curves 1 to 1.5 looks calm; more makes the curve bulge out, and far more makes
/// it cross itself.
///
/// Refused: ends that touch each other, a curve that stands still at its end, a pull that is not above 0, and ends for
/// which the new curve would have to stop and turn round, as between two lines that lie on each other.
pub fn blend(one: (&Segment, bool), other: (&Segment, bool), smooth: [Smooth; 2], pull: [f64; 2]) -> Result<Spline> {
    for segment in [one.0, other.0] {
        segment.check().map_err(Error::refused)?;
    }
    if !pull.iter().all(|&pull| pull > 0.0 && pull.is_finite()) {
        return Err(Error::refused("the pull at an end of a joining curve is not above 0"));
    }
    let place = |(segment, at_end): (&Segment, bool)| if at_end { segment.end_point() } else { segment.start_point() };
    let points = [place(one), place(other)];
    let far = (points[1] - points[0]).length();
    if !(far > TOUCH && far.is_finite()) {
        return Err(Error::refused("the two ends touch each other: there is nothing to join"));
    }
    let ends = [one.0.beyond(one.1)?, other.0.beyond(other.1)?.reversed()];
    // The derivatives that each end asks for, times the length of the parameter
    let known = |i: usize| -> Vec<Vec3> {
        let CurveEnd { direction, bend } = ends[i];
        let speed = direction.unwrap_or(Vec3::ZERO) * (pull[i] * far);
        let turn = bend.unwrap_or(Vec3::ZERO) * (pull[i] * far).powi(2);
        if smooth[i] == Smooth::Bend { vec![speed, turn] } else { vec![speed] }
    };
    let (first, last) = (known(0), known(1));
    let degree = first.len() + last.len() + 1;
    let n = degree as f64;
    // The points next to an end, from the end inwards; `way` is 1 at the first end and -1 at the last one
    let near = |end: Vec3, known: &[Vec3], way: f64| {
        let step = known[0] * (way / n);
        let mut row = vec![end, end + step];
        if let Some(turn) = known.get(1) {
            row.push(end + step * 2.0 + *turn / (n * (n - 1.0)));
        }
        row
    };
    let mut net = near(points[0], &first, 1.0);
    net.extend(near(points[1], &last, -1.0).into_iter().rev());
    let mut knots = vec![0.0; degree + 1];
    knots.extend(vec![far; degree + 1]);
    let curve = Spline { degree, knots, points: net, weights: Vec::new() };
    curve.check().map_err(Error::refused)?;
    if slowest(&curve, far) < SLOWEST {
        return Err(Error::refused("a curve between these ends would have to stop and turn round"));
    }
    Ok(curve)
}

/// The least speed of a curve whose parameter runs from 0 to `last`.
fn slowest(curve: &Spline, last: f64) -> f64 {
    let speed = |i: f64| curve.derivatives(last * (i / LOOKS as f64).clamp(0.0, 1.0))[1].length();
    let mut least = f64::INFINITY;
    for i in 0..=LOOKS {
        let here = speed(i as f64);
        // Only where the speed is about to vanish between two looks it matters how low it gets there
        if here < 0.1 {
            let (mut low, mut high) = (i as f64 - 1.0, i as f64 + 1.0);
            for _ in 0..60 {
                let third = (high - low) / 3.0;
                if speed(low + third) < speed(high - third) {
                    high -= third;
                } else {
                    low += third;
                }
            }
            least = least.min(speed(low));
        }
        least = least.min(here);
    }
    least
}
