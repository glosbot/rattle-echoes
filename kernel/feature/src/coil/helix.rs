// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves around an axis as splines. No spline is a helix; these are fitted until they are nearly one.

use crate::skin::{Kind, Ride};
use geom::{Frame, Spline};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::TAU;

/// How far a point that a curve carries may lie beside its true way, in millimetres: a tenth of what the kernel counts
/// as touching.
const NEAR: f64 = 1e-7;

/// The angle between two places from which the first and second derivative are computed. With six places around the
/// middle the rule of differences is right to its sixth power.
const STEP: f64 = 4e-3;

/// A plane that moves around an axis, in the coordinates of a frame: `place` gives its origin, its x and its y for each
/// angle, also a little before `from` and behind `to`. The outline reaches `reach` millimetres from the origin. `place`
/// is smooth: its third derivative has no jumps.
pub(crate) fn wound(axis: &Frame, from: f64, to: f64, reach: f64, place: &dyn Fn(f64) -> [Vec3; 3]) -> Result<Ride> {
    let turns = (to - from) / TAU;
    let mut spans = (12.0 * turns).ceil().max(1.0) as usize;
    loop {
        let angle = |i: usize| from + (to - from) * i as f64 / spans as f64;
        let knots: Vec<[[Vec3; 3]; 3]> = (0..=spans).map(|i| derivatives(place, angle(i))).collect();
        let step = (to - from) / spans as f64;
        let curves = [0, 1, 2].map(|k| quintic(&knots.iter().map(|knot| knot[k]).collect::<Vec<_>>(), step));
        // The curves are farthest from the true way near the middle between two knots
        let mut worst: f64 = 0.0;
        for i in 0..spans {
            let (share, truth) = ((i as f64 + 0.5) / spans as f64, place((angle(i) + angle(i + 1)) / 2.0));
            let off = [0, 1, 2].map(|k: usize| (curves[k].point(share) - truth[k]).length());
            worst = worst.max(off[0] + reach * (off[1] + off[2]));
        }
        if worst <= NEAR {
            let world = |curve: &Spline, point: bool| {
                let put = |p: &Vec3| if point { axis.point(*p) } else { axis.vector(*p) };
                Spline { points: curve.points.iter().map(put).collect(), ..curve.clone() }
            };
            let curves = [world(&curves[0], true), world(&curves[1], false), world(&curves[2], false)];
            let [origin, x, y] = [0, 1, 2].map(|k: usize| curves[k].point(0.0));
            let z = x.cross(y).unit().ok_or_else(|| Error::broken("a plane without a normal"))?;
            return Ok(Ride { kind: Kind::Wound(*axis), start: Matrix { x, y, z, origin }, curves, smooth: true });
        }
        if !worst.is_finite() || spans > 1 << 16 {
            return Err(Error::refused(format!("a curve with {turns} turns does not become exact to {NEAR} mm")));
        }
        spans *= 2;
    }
}

/// Origin, x and y at an angle, each with its first and second derivative.
fn derivatives(place: &dyn Fn(f64) -> [Vec3; 3], angle: f64) -> [[Vec3; 3]; 3] {
    let at = [-3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0].map(|k| place(angle + k * STEP));
    const FIRST: [f64; 7] = [-1.0 / 60.0, 3.0 / 20.0, -3.0 / 4.0, 0.0, 3.0 / 4.0, -3.0 / 20.0, 1.0 / 60.0];
    const SECOND: [f64; 7] = [1.0 / 90.0, -3.0 / 20.0, 1.5, -49.0 / 18.0, 1.5, -3.0 / 20.0, 1.0 / 90.0];
    [0, 1, 2].map(|curve: usize| {
        let middle = at[3][curve];
        let sum = |rule: &[f64; 7]| (0..7).fold(Vec3::ZERO, |sum, k| sum + (at[k][curve] - middle) * rule[k]);
        [middle, sum(&FIRST) / STEP, sum(&SECOND) / (STEP * STEP)]
    })
}

/// The curve of degree 5 with knots from 0 to 1 in even steps, which has these points and derivatives there. `step` is
/// the distance of two knots in the parameter of the derivatives. Each inner knot counts three times: the second
/// derivative goes on without a jump.
fn quintic(at: &[[Vec3; 3]], step: f64) -> Spline {
    let spans = at.len() - 1;
    // The six control points of each span as a Bezier curve
    let bezier = |i: usize| {
        let [[a, da, dda], [b, db, ddb]] = [at[i], at[i + 1]];
        let (first, second) = (step / 5.0, step * step / 20.0);
        [
            a,
            a + da * first,
            a + da * (2.0 * first) + dda * second,
            b - db * (2.0 * first) + ddb * second,
            b - db * first,
            b,
        ]
    };
    let mut points = bezier(0)[..3].to_vec();
    let mut knots = vec![0.0; 6];
    for i in 1..spans {
        let (before, behind) = (bezier(i - 1), bezier(i));
        points.extend([before[3], before[4] * 2.0 - before[3], behind[2]]);
        knots.extend([i as f64 / spans as f64; 3]);
    }
    points.extend(&bezier(spans - 1)[3..]);
    knots.extend([1.0; 6]);
    Spline { degree: 5, knots, points, weights: Vec::new() }
}
