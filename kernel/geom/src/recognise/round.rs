// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Small sums over places: middles, main directions, circles and conics.

use crate::Frame;
use num::{Vec3, solve};
use std::array::from_fn;

/// The middle of places.
pub fn middle(places: &[Vec3]) -> Vec3 {
    places.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / places.len().max(1) as f64
}

/// The main directions of a symmetric matrix with their values, the smallest first (Jacobi's rotations).
pub fn directions<const N: usize>(mut matrix: [[f64; N]; N]) -> [(f64, [f64; N]); N] {
    let mut turned: [[f64; N]; N] = from_fn(|i| from_fn(|j| f64::from(u8::from(i == j))));
    for _ in 0..60 {
        let beside: f64 = (0..N).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| matrix[i][j].powi(2)).sum();
        let along: f64 = (0..N).map(|i| matrix[i][i].powi(2)).sum();
        if beside <= 1e-34 * along || beside == 0.0 {
            break;
        }
        for i in 0..N {
            for j in 0..i {
                if matrix[i][j] == 0.0 {
                    continue;
                }
                let half = (matrix[j][j] - matrix[i][i]) / (2.0 * matrix[i][j]);
                let sign = if half < 0.0 { -1.0 } else { 1.0 };
                let tan = sign / (half.abs() + (half * half + 1.0).sqrt());
                let cos = 1.0 / (tan * tan + 1.0).sqrt();
                let sin = tan * cos;
                for k in 0..N {
                    let (a, b) = (matrix[k][i], matrix[k][j]);
                    (matrix[k][i], matrix[k][j]) = (cos * a - sin * b, sin * a + cos * b);
                }
                for k in 0..N {
                    let (a, b) = (matrix[i][k], matrix[j][k]);
                    (matrix[i][k], matrix[j][k]) = (cos * a - sin * b, sin * a + cos * b);
                }
                for row in &mut turned {
                    let (a, b) = (row[i], row[j]);
                    (row[i], row[j]) = (cos * a - sin * b, sin * a + cos * b);
                }
            }
        }
    }
    let mut found: [(f64, [f64; N]); N] = from_fn(|k| (matrix[k][k], from_fn(|i| turned[i][k])));
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

/// The sum of each vector times itself.
pub fn squares<const N: usize>(rows: impl Iterator<Item = [f64; N]>) -> [[f64; N]; N] {
    let mut sum = [[0.0; N]; N];
    for row in rows {
        for i in 0..N {
            for j in 0..N {
                sum[i][j] += row[i] * row[j];
            }
        }
    }
    sum
}

/// The three main directions of vectors, the one in which they reach least first.
pub fn axes(vectors: impl Iterator<Item = Vec3>) -> [Vec3; 3] {
    directions(squares(vectors.map(|v| [v.x, v.y, v.z]))).map(|(_, [x, y, z])| Vec3::new(x, y, z))
}

/// The plane that lies nearest to places, with its origin in their middle and x where they reach farthest.
pub fn plane(places: &[Vec3]) -> Option<Frame> {
    let origin = middle(places);
    let [least, _, most] = axes(places.iter().map(|p| *p - origin));
    Frame::new(origin, least, most)
}

/// The middle and the radius of the circle nearest to flat places (Kasa): the square of the distance from the middle is
/// a linear function of x and y.
pub fn flat_circle(places: &[[f64; 2]]) -> Option<([f64; 2], f64)> {
    let count = places.len() as f64;
    let mean = [0, 1].map(|k| places.iter().map(|p| p[k]).sum::<f64>() / count);
    let rows = places.iter().map(|p| {
        let (x, y) = (p[0] - mean[0], p[1] - mean[1]);
        ([x, y, 1.0], x * x + y * y)
    });
    let [a, b, c] = fitted(rows)?;
    let (x, y) = (a / 2.0, b / 2.0);
    let radius = (c + x * x + y * y).sqrt();
    (radius > 0.0).then_some(([x + mean[0], y + mean[1]], radius))
}

/// The numbers for which the rows times them come nearest to the values behind the rows.
pub fn fitted<const N: usize>(rows: impl Iterator<Item = ([f64; N], f64)>) -> Option<[f64; N]> {
    let mut matrix = [[0.0; N]; N];
    let mut right = [0.0; N];
    for (row, value) in rows {
        for i in 0..N {
            right[i] += row[i] * value;
            for j in 0..N {
                matrix[i][j] += row[i] * row[j];
            }
        }
    }
    solve(matrix, right)
}

/// The circle nearest to places in space.
pub fn circle(places: &[Vec3]) -> Option<(Frame, f64)> {
    let plane = plane(places)?;
    let flat: Vec<[f64; 2]> = places.iter().map(|p| plane.local(*p)).map(|p| [p.x, p.y]).collect();
    let ([x, y], radius) = flat_circle(&flat)?;
    Some((Frame { origin: plane.point(Vec3::new(x, y, 0.0)), ..plane }, radius))
}

/// The ellipse nearest to places in space: its frame and both radii. The equation of a conic, a x² + b xy + c y² + d x + e y
/// = 1, is linear in its five numbers. `None` for other conics.
pub fn ellipse(places: &[Vec3]) -> Option<(Frame, f64, f64)> {
    let plane = plane(places)?;
    let size = places.iter().map(|p| (*p - plane.origin).length()).fold(0.0, f64::max);
    let flat: Vec<[f64; 2]> = places.iter().map(|p| plane.local(*p) / size).map(|p| [p.x, p.y]).collect();
    let [a, b, c, d, e] = fitted(flat.iter().map(|&[x, y]| ([x * x, x * y, y * y, x, y], 1.0)))?;
    conic([a, b / 2.0, c, d / 2.0, e / 2.0, -1.0], &plane, size)
}

/// The ellipse on which a piece of a spline with three points lies: with s, t and r as the shares of the three points in a
/// place of their plane, t² = 4 k s r, where k = middle weight² / (first weight · last weight).
pub fn of_three(points: [Vec3; 3], k: f64) -> Option<(Frame, f64, f64)> {
    let plane = Frame::new(points[0], (points[1] - points[0]).cross(points[2] - points[0]), points[1] - points[0])?;
    let size = points.iter().map(|p| (*p - plane.origin).length()).fold(0.0, f64::max);
    let [_, p, q] = points.map(|p| plane.local(p) / size);
    // The shares as functions of x and y: [by x, by y, at 0]
    let turn = p.x * q.y - p.y * q.x;
    let middle = [q.y / turn, -q.x / turn, 0.0];
    let last = [-p.y / turn, p.x / turn, 0.0];
    let first = [-middle[0] - last[0], -middle[1] - last[1], 1.0];
    let part = |i: usize, j: usize| middle[i] * middle[j] - 2.0 * k * (first[i] * last[j] + first[j] * last[i]);
    conic([part(0, 0), part(0, 1), part(1, 1), part(0, 2), part(1, 2), part(2, 2)], &plane, size)
}

/// The ellipse a x² + 2 b xy + c y² + 2 d x + 2 e y + f = 0 in a plane, whose lengths are parts of `size`.
fn conic([a, b, c, d, e, f]: [f64; 6], plane: &Frame, size: f64) -> Option<(Frame, f64, f64)> {
    let turn = a * c - b * b;
    if !(turn > 0.0) {
        return None;
    }
    let (x, y) = ((b * e - c * d) / turn, (b * d - a * e) / turn);
    let level = -(d * x + e * y + f);
    let [(low, along), (high, _)] = directions([[a / level, b / level], [b / level, c / level]]);
    if !(low > 0.0 && high.is_finite()) {
        return None;
    }
    let origin = plane.point(Vec3::new(x, y, 0.0) * size);
    let frame = Frame::new(origin, plane.z, plane.vector(Vec3::new(along[0], along[1], 0.0)))?;
    Some((frame, size / low.sqrt(), size / high.sqrt()))
}
