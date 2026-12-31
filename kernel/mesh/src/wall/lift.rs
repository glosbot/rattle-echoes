// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a corner goes when all flat sides around it move outwards by the same distance.

use num::Vec3;

/// The directions in which a symmetric 3 x 3 matrix only stretches, with how much, the largest first (C. Jacobi, 1846).
fn stretches(mut m: [[f64; 3]; 3]) -> [(f64, Vec3); 3] {
    let mut axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..12 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if m[p][q].abs() <= 1e-300 {
                continue;
            }
            let half: f64 = (m[q][q] - m[p][p]) / (2.0 * m[p][q]);
            let tangent = half.signum() / (half.abs() + half.hypot(1.0));
            let cosine = 1.0 / tangent.hypot(1.0);
            let sine = tangent * cosine;
            for row in &mut m {
                (row[p], row[q]) = (cosine * row[p] - sine * row[q], sine * row[p] + cosine * row[q]);
            }
            for k in 0..3 {
                (m[p][k], m[q][k]) = (cosine * m[p][k] - sine * m[q][k], sine * m[p][k] + cosine * m[q][k]);
            }
            for axis in &mut axes {
                (axis[p], axis[q]) = (cosine * axis[p] - sine * axis[q], sine * axis[p] + cosine * axis[q]);
            }
        }
    }
    let mut all = [0, 1, 2].map(|k| (m[k][k], Vec3::new(axes[0][k], axes[1][k], axes[2][k])));
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all
}

/// The shortest step after which a corner lies at a distance of 1 before each of some planes through it, and by how much
/// it misses the one that it misses most. `sides` are the unit normals of the planes with how much each counts.
///
/// Up to three planes are met exactly. More have a common corner only when they fit together; where the best step for few
/// directions misses no plane by more than `loose`, no longer step is looked for.
pub fn lift(sides: &[(Vec3, f64)], loose: f64) -> Option<(Vec3, f64)> {
    let mut matrix = [[0.0; 3]; 3];
    let mut sum = Vec3::ZERO;
    for &(n, weight) in sides {
        let own = [n.x, n.y, n.z];
        for i in 0..3 {
            (0..3).for_each(|j| matrix[i][j] += weight * own[i] * own[j]);
        }
        sum = sum + n * weight;
    }
    let stretches = stretches(matrix);
    if !(stretches[0].0 > 0.0) {
        return None;
    }
    let mut step = Vec3::ZERO;
    let mut found: Vec<(Vec3, f64)> = Vec::with_capacity(3);
    for (size, axis) in stretches {
        if size <= 1e-13 * stretches[0].0 {
            break;
        }
        step = step + axis * (axis.dot(sum) / size);
        // Once more for what rounding left
        let left = sides.iter().fold(Vec3::ZERO, |all, (n, weight)| all + *n * (weight * (1.0 - n.dot(step))));
        let more = step + axis * (axis.dot(left) / size);
        let off = |step: Vec3| sides.iter().map(|(n, _)| (n.dot(step) - 1.0).abs()).fold(0.0, f64::max);
        found.push(if off(more) < off(step) { (more, off(more)) } else { (step, off(step)) });
    }
    let first = |limit: f64| found.iter().find(|(_, off)| *off <= limit).copied();
    first(1e-9).or_else(|| first(loose)).or_else(|| found.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_planes_meet_in_one_corner() {
        let (step, off) = lift(&[(Vec3::X, 1.0), (Vec3::Y, 5.0), (Vec3::Z, 0.1)], 0.0).unwrap();
        assert!((step - Vec3::new(1.0, 1.0, 1.0)).length() < 1e-14 && off < 1e-14);
        // Two planes leave a line: the nearest place on it
        let (step, off) = lift(&[(Vec3::X, 1.0), (Vec3::Y, 1.0), (Vec3::Y, 3.0)], 0.0).unwrap();
        assert!((step - Vec3::new(1.0, 1.0, 0.0)).length() < 1e-14 && off < 1e-14);
        let (step, _) = lift(&[(Vec3::Z, 2.0)], 0.0).unwrap();
        assert!((step - Vec3::Z).length() < 1e-14);
        assert!(lift(&[], 0.0).is_none());
    }

    #[test]
    fn four_planes_that_do_not_fit_say_so() {
        let slant = |x: f64, y: f64| Vec3::new(x, y, 1.0).unit().unwrap();
        // The four sides of a pyramid do fit; with one steeper they do not
        let fit = [slant(1.0, 0.0), slant(-1.0, 0.0), slant(0.0, 1.0), slant(0.0, -1.0)].map(|n| (n, 1.0));
        let (step, off) = lift(&fit, 0.0).unwrap();
        assert!((step - Vec3::Z * 2f64.sqrt()).length() < 1e-14 && off < 1e-14);
        let not = [slant(3.0, 0.0), slant(-1.0, 0.0), slant(0.0, 1.0), slant(0.0, -1.0)].map(|n| (n, 1.0));
        assert!(lift(&not, 0.0).unwrap().1 > 0.05);
    }
}
