// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves of degree 3 that follow a motion which is only known place by place.

use crate::skin::curves::{FOLLOW, cubic};
use geom::Spline;
use num::{Error, Result, Vec3};

/// So many times a step is halved before the motion counts as no smooth one.
const DEEPEST: u32 = 14;

/// The origin, x and y of the plane of an outline, and with a taper how fast x and y grow because of it.
pub(super) type Pose = Vec<Vec3>;

/// One step: its ends, and the four control points of every curve.
struct Step {
    from: f64,
    to: f64,
    nets: Vec<[Vec3; 4]>,
}

/// How fast a motion goes at a place, from places on the inner side of `ends` when it is one of them.
fn speed(pose: &impl Fn(f64) -> Result<Pose>, v: f64, ends: (f64, f64)) -> Result<Pose> {
    let h = 1e-3 * (ends.1 - ends.0);
    let (places, shares): (Vec<f64>, Vec<f64>) = if v - ends.0 >= 2.0 * h && ends.1 - v >= 2.0 * h {
        (vec![-2.0, -1.0, 1.0, 2.0], vec![1.0 / 12.0, -8.0 / 12.0, 8.0 / 12.0, -1.0 / 12.0])
    } else {
        let side = if v - ends.0 < 2.0 * h { 1.0 } else { -1.0 };
        // The five point formula to one side
        let shares = [-25.0 / 12.0, 4.0, -3.0, 4.0 / 3.0, -0.25];
        ((0..5).map(|i| side * i as f64).collect(), shares.iter().map(|share| share * side).collect())
    };
    let mut sum: Pose = Vec::new();
    for (place, share) in places.iter().zip(&shares) {
        let there = pose(v + place * h)?;
        sum.resize(there.len(), Vec3::ZERO);
        for (sum, there) in sum.iter_mut().zip(&there) {
            *sum = *sum + *there * (share / h);
        }
    }
    Ok(sum)
}

/// The curves of a motion over 0 to 1, with common knots. It is smooth between the `stops`. `reach` is the greatest
/// distance of the outline from the origin of its plane.
pub(super) fn followed(pose: &impl Fn(f64) -> Result<Pose>, stops: &[f64], reach: f64) -> Result<Vec<Spline>> {
    let mut steps: Vec<Step> = Vec::new();
    for ends in stops.windows(2) {
        let ends = (ends[0], ends[1]);
        let node = |v: f64| -> Result<(f64, Pose, Pose)> { Ok((v, pose(v)?, speed(pose, v, ends)?)) };
        let mut open = vec![(node(ends.0)?, node(ends.1)?, 0)];
        while let Some((one, two, depth)) = open.pop() {
            let third = (two.0 - one.0) / 3.0;
            let net = |i: usize| [one.1[i], one.1[i] + one.2[i] * third, two.1[i] - two.2[i] * third, two.1[i]];
            let nets: Vec<[Vec3; 4]> = (0..one.1.len()).map(net).collect();
            let mut close = true;
            for part in [0.25, 0.5, 0.75] {
                let there = pose(one.0 + (two.0 - one.0) * part)?;
                let off = |i: usize| (cubic(&nets[i], part) - there[i]).length() * if i == 0 { 1.0 } else { reach };
                close &= (0..nets.len()).map(off).sum::<f64>() <= FOLLOW / 2.0;
            }
            if close {
                steps.push(Step { from: one.0, to: two.0, nets });
                continue;
            }
            if depth == DEEPEST {
                return Err(Error::refused(format!("the way of the outline cannot be followed within {FOLLOW} mm")));
            }
            let half = node((one.0 + two.0) / 2.0)?;
            open.push((half.clone(), two, depth + 1));
            open.push((one, half, depth + 1));
        }
    }
    joined(&steps)
}

fn joined(steps: &[Step]) -> Result<Vec<Spline>> {
    let last = steps.last().ok_or_else(|| Error::broken("a motion without a step"))?;
    let count = last.nets.len();
    // Where the motion changes its speed at once the curves have a corner of their net
    let smooth = |pair: &[Step]| {
        (0..count).all(|i| {
            let ways = [
                (pair[0].nets[i][3] - pair[0].nets[i][2]) / (pair[0].to - pair[0].from),
                (pair[1].nets[i][1] - pair[1].nets[i][0]) / (pair[1].to - pair[1].from),
            ];
            (ways[0] - ways[1]).length() <= 1e-6 * (ways[0].length() + ways[1].length()) + 1e-9
        })
    };
    let creases: Vec<bool> = steps.windows(2).map(|pair| !smooth(pair)).collect();
    let mut knots = vec![0.0; 4];
    for (step, crease) in steps.iter().zip(&creases) {
        knots.extend(vec![step.to; if *crease { 3 } else { 2 }]);
    }
    knots.extend([1.0; 4]);
    let curve = |i: usize| {
        let mut points = vec![steps[0].nets[i][0]];
        for (k, step) in steps.iter().enumerate() {
            points.extend([step.nets[i][1], step.nets[i][2]]);
            if creases.get(k).is_some_and(|crease| *crease) {
                points.push(step.nets[i][3]);
            }
        }
        points.push(last.nets[i][3]);
        let curve = Spline { degree: 3, knots: knots.clone(), points, weights: Vec::new() };
        curve.check().map_err(|why| Error::broken(format!("the way of the outline: {why}")))?;
        Ok(curve)
    };
    (0..count).map(curve).collect()
}
