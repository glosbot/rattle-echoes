// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curve of a spline entity that has only the points on it.

use geom::Spline;
use num::{Result, Vec3};

/// The curve of degree 3 through all points as drawing programs lay it: the parameter is the length of the straight ways
/// between them, an end with a direction is passed at the speed 1, and one without is not bent. A closed curve bends
/// evenly everywhere. Neighbours must not lie on one another.
pub fn through(points: &[Vec3], closed: bool, ends: [Option<Vec3>; 2]) -> Result<Spline> {
    if closed {
        return Spline::through_with(points, true, &vec![None; points.len()]);
    }
    let mut places = vec![0.0];
    for pair in points.windows(2) {
        places.push(places[places.len() - 1] + (pair[1] - pair[0]).length());
    }
    let speeds = speeds(points, &places, ends.map(|end| end.and_then(Vec3::unit)));
    let mut ways = vec![None; points.len()];
    if let ([first, .., last], [from, .., to]) = (&mut ways[..], &speeds[..]) {
        (*first, *last) = (Some(*from), Some(*to));
    }
    Spline::through_at(points, &places, &ways)
}

/// The derivatives in all points: equal bends from both sides in the inner ones, none in an end without a direction.
/// Three neighbours are bound by each equation, so one sweep there and one back solve them.
fn speeds(points: &[Vec3], places: &[f64], ends: [Option<Vec3>; 2]) -> Vec<Vec3> {
    let count = points.len();
    if count < 2 {
        return vec![Vec3::ZERO; count];
    }
    let step = |i: usize| places[i + 1] - places[i];
    let slope = |i: usize| (points[i + 1] - points[i]) / step(i);
    // Each speed is `free - share * (the next one)`
    let mut sweep: Vec<(f64, Vec3)> = Vec::with_capacity(count);
    sweep.push(ends[0].map_or((0.5, slope(0) * 1.5), |way| (0.0, way)));
    for i in 1..count - 1 {
        let (before, after) = (step(i), step(i - 1));
        let (share, free) = sweep[i - 1];
        let own = 2.0 * (before + after) - before * share;
        let right = slope(i - 1) * (3.0 * before) + slope(i) * (3.0 * after);
        sweep.push((after / own, (right - free * before) / own));
    }
    let (share, free) = sweep[count - 2];
    let mut speeds = vec![Vec3::ZERO; count];
    speeds[count - 1] = ends[1].unwrap_or_else(|| (slope(count - 2) * 3.0 - free) / (2.0 - share));
    for i in (0..count - 1).rev() {
        speeds[i] = sweep[i].1 - speeds[i + 1] * sweep[i].0;
    }
    speeds
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three points at equal steps: the speeds and the middle of each half can be worked out by hand.
    #[test]
    fn unbent_ends() {
        let points = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(3.0, 4.0, 0.0), Vec3::new(6.0, 0.0, 0.0)];
        let curve = through(&points, false, [None, None]).unwrap();
        assert_eq!(curve.domain(), (0.0, 10.0));
        for end in [0.0, 10.0] {
            assert!(curve.derivatives(end)[2].length() < 1e-12);
        }
        // y = 4 (3 t - t^3) / 2 with t = 1/2 on the first half
        assert!((curve.point(2.5) - Vec3::new(1.5, 2.75, 0.0)).length() < 1e-12);
        let up = Vec3::new(0.0, 2.0, 0.0);
        let curve = through(&points, false, [Some(up), None]).unwrap();
        assert!((curve.derivatives(0.0)[1] - Vec3::new(0.0, 1.0, 0.0)).length() < 1e-12);
        assert!(curve.derivatives(10.0)[2].length() < 1e-12);
        assert!((curve.point(5.0) - points[1]).length() < 1e-12);
        let line = through(&points[..2], false, [None, None]).unwrap();
        assert!((line.point(2.5) - points[1] * 0.5).length() < 1e-12);
    }
}
