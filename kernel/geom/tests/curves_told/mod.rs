// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the judges are told about a curve, with the names that `told` in `cases/judges/ops/curves.py` gives.

use crate::judged::Ours;
use geom::{Curve, Segment};
use num::Vec3;

/// The knots of a rule that is exact up to degree 9, over -1 to 1, with their shares.
const PLACES: [(f64, f64); 5] = [
    (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (0.906_179_845_938_664, 0.236_926_885_056_189_1),
];

/// Length and centre of a curve by sums that share nothing with the kernel but points and derivatives.
fn sums(segment: &Segment) -> (f64, Vec3) {
    let mut cuts = vec![segment.start, segment.end];
    if let Curve::Spline(spline) = &segment.curve {
        let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
        cuts.extend(spline.knots.iter().filter(|&&t| t > low && t < high));
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
    }
    let parts = (2000 / cuts.len()).max(8);
    let (mut length, mut sum) = (0.0, Vec3::ZERO);
    for pair in cuts.windows(2) {
        let half = (pair[1] - pair[0]) / (2 * parts) as f64;
        for i in 0..parts {
            for (place, share) in PLACES {
                let t = pair[0] + half * ((2 * i + 1) as f64 + place);
                let [point, along, _] = segment.curve.derivatives(t);
                let step = share * half.abs() * along.length();
                length += step;
                sum = sum + point * step;
            }
        }
    }
    (length, sum / length)
}

/// Length, centre, box, and `count` points `p0`, `p1`, ... that part the curve into pieces of the same length.
#[allow(dead_code)]
pub fn told(segment: &Segment, count: usize) -> num::Result<Ours> {
    let mut values = boxless(segment, count)?;
    let (low, high) = segment.bounds();
    values.values.push(("box".into(), [low.x, low.y, low.z, high.x, high.y, high.z].to_vec()));
    Ok(values)
}

/// `told` without the box.
#[allow(dead_code)]
pub fn boxless(segment: &Segment, count: usize) -> num::Result<Ours> {
    let (length, centre) = sums(segment);
    let mut values = vec![("length".into(), vec![length]), ("centre".into(), list(centre))];
    for (i, t) in segment.evenly(count)?.into_iter().enumerate() {
        values.push((format!("p{i}"), list(segment.curve.point(t))));
    }
    Ok(Ours { values, ..Ours::default() })
}

/// A list of three numbers as a point.
#[allow(dead_code)]
pub fn vec(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// A parameter that is a list of points.
#[allow(dead_code)]
pub fn points(case: &crate::judged::Case, name: &str) -> Vec<Vec3> {
    case.rows(name).iter().map(|p| Vec3::new(p[0], p[1], p.get(2).copied().unwrap_or(0.0))).collect()
}

/// A point as a list of three numbers.
#[allow(dead_code)]
pub fn list(p: Vec3) -> Vec<f64> {
    vec![p.x, p.y, p.z]
}
