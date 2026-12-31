// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A curve through places and directions that a function gives, with the parameter of the function.

use geom::Spline;
use num::Vec3;

/// More steps than this are not made.
const MOST: usize = 4000;

/// The curve of degree 3 that goes with a function: it has its places and directions between any two steps. `stops` are
/// the parameters where the steps begin and end at first; a step is halved until its curve is `near` the function at five
/// places. `None` when the function has no answer somewhere, or when `MOST` steps are not enough.
pub fn through(
    at: &dyn Fn(f64) -> Option<(Vec3, Vec3)>,
    stops: &[f64],
    near: &dyn Fn(Vec3, Vec3) -> bool,
) -> Option<Spline> {
    #[derive(Clone, Copy)]
    struct End {
        t: f64,
        p: Vec3,
        way: Vec3,
    }
    let end = |t: f64| {
        let (p, way) = at(t)?;
        (p.is_finite() && way.is_finite()).then_some(End { t, p, way })
    };
    let (Some(&first), Some(&last)) = (stops.first(), stops.last()) else { return None };
    let mut waiting: Vec<End> = Vec::with_capacity(stops.len());
    for &t in stops.iter().rev() {
        waiting.push(end(t)?);
    }
    let mut from = waiting.pop()?;
    let mut done = vec![from];
    while let Some(&to) = waiting.last() {
        let long = to.t - from.t;
        let good = [0.5, 0.25, 0.75, 0.1, 0.9].iter().all(|&s| {
            let Some((p, _)) = at(from.t + long * s) else { return false };
            let (a, b) = (1.0 - s, s);
            let curve =
                from.p * (a * a * (1.0 + 2.0 * b)) + from.way * (a * a * b * long) + to.p * (b * b * (1.0 + 2.0 * a))
                    - to.way * (b * b * a * long);
            near(curve, p)
        });
        if good || long <= 1e-9 * (last - first) {
            done.push(to);
            from = to;
            waiting.pop();
        } else {
            if done.len() + waiting.len() > MOST {
                return None;
            }
            waiting.push(end(from.t + long / 2.0)?);
        }
    }
    let mut knots = vec![first; 4];
    let mut points = vec![done[0].p];
    for (i, two) in done.windows(2).enumerate() {
        let third = (two[1].t - two[0].t) / 3.0;
        points.extend([two[0].p + two[0].way * third, two[1].p - two[1].way * third]);
        if i + 2 < done.len() {
            knots.extend([two[1].t; 2]);
        }
    }
    points.push(done[done.len() - 1].p);
    knots.extend([last; 4]);
    let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
    spline.check().is_ok().then_some(spline)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_a_circle() {
        let at = |t: f64| {
            let (sin, cos) = t.sin_cos();
            Some((Vec3::new(5.0 * cos, 5.0 * sin, 0.0), Vec3::new(-5.0 * sin, 5.0 * cos, 0.0)))
        };
        let spline = through(&at, &[0.0, 1.0, 6.0], &|a, b| (a - b).length() < 1e-7).unwrap();
        for i in 0..=1000 {
            let t = 6.0 * f64::from(i) / 1000.0;
            assert!((spline.point(t) - at(t).unwrap().0).length() < 2e-7, "{t}");
        }
        assert!(through(&|_| None, &[0.0, 1.0], &|_, _| true).is_none());
        assert!(through(&at, &[], &|_, _| true).is_none());
    }
}
