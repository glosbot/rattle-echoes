// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The spline that follows a function within a limit.

use crate::Spline;
use num::{Error, Result, Vec3};

/// So often a step can be halved.
const HALVINGS: u32 = 40;
/// More steps than this are refused.
const MOST: usize = 200_000;

/// Point, first and second derivative at a parameter. Where they jump, `true` asks for those before the place.
pub(crate) type Function<'a> = &'a dyn Fn(f64, bool) -> Result<[Vec3; 3]>;

struct Step {
    from: f64,
    to: f64,
    /// The points of the polynomial of degree 5 with the function's derivatives at both ends.
    points: [Vec3; 6],
}

fn step(function: Function, from: f64, to: f64) -> Result<Step> {
    let (a, b, h) = (function(from, false)?, function(to, true)?, to - from);
    let points = [
        a[0],
        a[0] + a[1] * (h / 5.0),
        a[0] + a[1] * (h * 0.4) + a[2] * (h * h / 20.0),
        b[0] - b[1] * (h * 0.4) + b[2] * (h * h / 20.0),
        b[0] - b[1] * (h / 5.0),
        b[0],
    ];
    Ok(Step { from, to, points })
}

fn at(points: &[Vec3; 6], share: f64) -> Vec3 {
    let mut row = *points;
    for level in 1..6 {
        for i in 0..6 - level {
            row[i] = row[i] * (1.0 - share) + row[i + 1] * share;
        }
    }
    row[0]
}

/// The spline of degree 5 that has the function's point and first two derivatives at its knots and runs at most `limit`
/// millimetres beside it, each place compared with the one at the same parameter, at 15 places between two knots. `stops`
/// are parameters that rise; the function has to be smooth between them. At a stop it may bend or speed up suddenly.
pub(crate) fn follow(function: Function, stops: &[f64], limit: f64) -> Result<Spline> {
    if limit.is_nan() || limit < 1e-9 {
        return Err(Error::refused("a spline beside a curve needs a limit of at least 1e-9 mm"));
    }
    let mut steps: Vec<Step> = Vec::new();
    for pair in stops.windows(2) {
        let mut waiting = vec![(pair[0], pair[1], HALVINGS)];
        while let Some((from, to, left)) = waiting.pop() {
            let step = step(function, from, to)?;
            let mut far = 0.0f64;
            for i in 1..16 {
                let share = i as f64 / 16.0;
                let away = function(from + (to - from) * share, false)?[0] - at(&step.points, share);
                far = far.max(away.length());
                if !away.length().is_finite() {
                    return Err(Error::refused("the curve is not finite"));
                }
            }
            if far <= 0.95 * limit {
                steps.push(step);
            } else if left == 0 || steps.len() + waiting.len() > MOST {
                return Err(Error::refused("no spline stays that close to the curve"));
            } else {
                let middle = from + (to - from) * 0.5;
                waiting.push((middle, to, left - 1));
                waiting.push((from, middle, left - 1));
            }
        }
    }
    let Some(first) = steps.first() else {
        return Err(Error::refused("a curve without a length"));
    };
    let mut knots = vec![first.from; 6];
    let mut points = first.points[..3].to_vec();
    for pair in steps.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let t = a.to;
        let (before, after) = (function(t, true)?, function(t, false)?);
        let same = |k: usize| (before[k] - after[k]).length() <= 1e-9 * (before[k].length() + after[k].length());
        points.push(a.points[3]);
        // As smooth as the function is: twice, once or not at all
        let times = if same(1) && same(2) {
            points.push(a.points[3] + (a.points[4] - a.points[3]) * ((b.to - a.from) / (a.to - a.from)));
            3
        } else if same(1) {
            points.extend([a.points[4], b.points[1]]);
            4
        } else {
            points.extend([a.points[4], b.points[0], b.points[1]]);
            5
        };
        points.push(b.points[2]);
        knots.extend(vec![t; times]);
    }
    let last = &steps[steps.len() - 1];
    points.extend_from_slice(&last.points[3..]);
    knots.extend([last.to; 6]);
    Ok(Spline { degree: 5, knots, points, weights: Vec::new() })
}
