// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves of degree 3, or 5 where that needs far fewer steps, that follow a motion which is only known place by place.

pub(super) use crate::skin::long::Pose;
use crate::skin::long::{DEEPEST, Node, Step, fewer, is_close, joined, speed, too_rough};
use geom::Spline;
use num::{Result, Vec3};

/// Control points of degree 3 with the places and speeds at both ends.
fn three(one: &Node, two: &Node, i: usize) -> Vec<Vec3> {
    let third = (two.0 - one.0) / 3.0;
    vec![one.1[i], one.1[i] + one.2[i] * third, two.1[i] - two.2[i] * third, two.1[i]]
}

/// The curves of a motion over 0 to 1, with common knots. It is smooth between the `stops`. `reach` is the greatest
/// distance of the outline from the origin of its plane.
pub(super) fn followed(pose: &impl Fn(f64) -> Result<Pose>, stops: &[f64], reach: f64) -> Result<Vec<Spline>> {
    let steps = short_steps(pose, stops, reach)?;
    match fewer(pose, stops, reach, steps.len())? {
        Some(curves) => Ok(curves),
        None => joined(&steps),
    }
}

/// Steps of degree 3, each between two stops.
fn short_steps(pose: &impl Fn(f64) -> Result<Pose>, stops: &[f64], reach: f64) -> Result<Vec<Step>> {
    let mut steps: Vec<Step> = Vec::new();
    for ends in stops.windows(2) {
        let ends = (ends[0], ends[1]);
        let node = |v: f64| -> Result<Node> { Ok((v, pose(v)?, speed(pose, v, ends)?)) };
        let mut open = vec![(node(ends.0)?, node(ends.1)?, 0)];
        while let Some((one, two, depth)) = open.pop() {
            let nets: Vec<Vec<Vec3>> = (0..one.1.len()).map(|i| three(&one, &two, i)).collect();
            let mut close = true;
            for part in [0.25, 0.5, 0.75] {
                close &= is_close(&nets, part, &pose(one.0 + (two.0 - one.0) * part)?, reach);
            }
            if close {
                steps.push(Step { from: one.0, to: two.0, nets });
                continue;
            }
            if depth == DEEPEST {
                return Err(too_rough());
            }
            let half = node((one.0 + two.0) / 2.0)?;
            open.push((half.clone(), two, depth + 1));
            open.push((one, half, depth + 1));
        }
    }
    Ok(steps)
}
