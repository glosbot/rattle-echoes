// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Small sums: the axes of a cloud, and the shortest way onto several planes.

use num::Vec3;

/// The numbers and directions that a symmetric matrix keeps, the smallest number first (Jacobi's turns). The directions
/// have length 1 and are square to each other.
pub fn axes(mut m: [[f64; 3]; 3]) -> [(f64, Vec3); 3] {
    let mut turned = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..50 {
        let off = m[0][1].abs() + m[0][2].abs() + m[1][2].abs();
        if off <= 1e-17 * (m[0][0].abs() + m[1][1].abs() + m[2][2].abs()) {
            break;
        }
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if m[p][q] == 0.0 {
                continue;
            }
            // The smaller of the two angles that bring this pair to 0
            let half = (m[q][q] - m[p][p]) / (2.0 * m[p][q]);
            let t = half.signum() / (half.abs() + (half * half + 1.0).sqrt());
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for row in &mut m {
                (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
            }
            let (one, two) = (m[p], m[q]);
            for k in 0..3 {
                (m[p][k], m[q][k]) = (c * one[k] - s * two[k], s * one[k] + c * two[k]);
            }
            for row in &mut turned {
                (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
            }
        }
    }
    let mut all = [0, 1, 2].map(|k| (m[k][k], Vec3::new(turned[0][k], turned[1][k], turned[2][k])));
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

/// Adds `weight` times the square of a direction to a matrix.
pub fn add_square(m: &mut [[f64; 3]; 3], way: Vec3, weight: f64) {
    let way = [way.x, way.y, way.z];
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] += weight * way[i] * way[j];
        }
    }
}

/// The shortest way that brings a point onto planes, each given by its normal and by how far the point lies above it. The
/// planes need not have a common point: then it is the place with the smallest sum of squares. Where planes are so nearly
/// parallel that the way would be longer than `most`, only their common direction counts.
pub fn onto(planes: &[(Vec3, f64)], most: f64) -> Vec3 {
    let mut m = [[0.0; 3]; 3];
    let mut right = Vec3::ZERO;
    for &(normal, above) in planes {
        add_square(&mut m, normal, 1.0);
        right = right - normal * above;
    }
    let axes = axes(m);
    let mut way = Vec3::ZERO;
    for (size, axis) in axes.into_iter().rev() {
        if size <= 1e-8 * axes[2].0 {
            break;
        }
        let next = way + axis * (right.dot(axis) / size);
        if next.length() > most {
            break;
        }
        way = next;
    }
    way
}
