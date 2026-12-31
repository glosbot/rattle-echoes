// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lays an edge onto its surfaces where they do not cross: on one surface alone, or where two touch.

use super::soup::Way;
use geom::{Curve, Segment, Spline, Surface};
use num::Vec3;
use std::sync::Arc;

/// Two surfaces whose normals differ by less than the root of this, in radians, do not say where on their crossing a
/// place is.
const BLIND: f64 = 1e-9;
/// How well a line or a circle has to fit to stay one, in millimetres.
const PLAIN: f64 = 1e-7;

/// The place nearest to `start` that fits some surfaces and some curves as well as they allow together. `None` when it is
/// farther than `most`.
pub(super) fn met(start: Vec3, surfaces: &[&Surface], curves: &[&Segment], most: f64) -> Option<Vec3> {
    let mut p = start;
    for _ in 0..60 {
        // The squares of the distances from all of them, as small as they get together
        let (mut matrix, mut right) = ([[0.0; 3]; 3], [0.0; 3]);
        let mut add = |n: Vec3, distance: f64| {
            let n3 = [n.x, n.y, n.z];
            for i in 0..3 {
                for j in 0..3 {
                    matrix[i][j] += n3[i] * n3[j];
                }
                right[i] += n3[i] * distance;
            }
        };
        for surface in surfaces {
            let foot = surface.nearest(p);
            if let Some(n) = surface.normal(foot.u, foot.v) {
                add(n, -foot.distance);
            }
        }
        for curve in curves {
            let t = open_nearest(curve, p);
            let way = curve.curve.point(t) - p;
            // Across the curve in two directions
            if let Some(tangent) = curve.curve.tangent(t)
                && let Some(frame) = geom::Frame::around(p, tangent)
            {
                add(frame.x, way.dot(frame.x));
                add(frame.y, way.dot(frame.y));
            }
        }
        let step = shortest(matrix, right);
        p = p + step;
        if !p.is_finite() || (p - start).length() > most {
            return None;
        }
        if step.length() < 1e-11 * (1.0 + p.length()) {
            break;
        }
    }
    Some(p)
}

/// The shortest step that solves a symmetric system. Along a direction about which it says nothing there is none: after
/// Jacobi, by turning the axes until the matrix has numbers on its diagonal only.
fn shortest(mut matrix: [[f64; 3]; 3], right: [f64; 3]) -> Vec3 {
    let mut axes = [Vec3::X, Vec3::Y, Vec3::Z];
    for _ in 0..12 {
        for (i, j) in [(0, 1), (0, 2), (1, 2)] {
            if matrix[i][j].abs() <= 1e-300 {
                continue;
            }
            let angle = 0.5 * (2.0 * matrix[i][j]).atan2(matrix[i][i] - matrix[j][j]);
            let (s, c) = angle.sin_cos();
            for row in &mut matrix {
                (row[i], row[j]) = (c * row[i] + s * row[j], c * row[j] - s * row[i]);
            }
            let (a, b) = (matrix[i], matrix[j]);
            for k in 0..3 {
                (matrix[i][k], matrix[j][k]) = (c * a[k] + s * b[k], c * b[k] - s * a[k]);
            }
            (axes[i], axes[j]) = (axes[i] * c + axes[j] * s, axes[j] * c - axes[i] * s);
        }
    }
    let right = Vec3::new(right[0], right[1], right[2]);
    let most = (0..3).map(|i| matrix[i][i]).fold(0.0, f64::max);
    let steps = (0..3).filter(|i| matrix[*i][*i] > BLIND * most);
    steps.fold(Vec3::ZERO, |sum, i| sum + axes[i] * (axes[i].dot(right) / matrix[i][i]))
}

/// The parameter of the nearest place of a curve that may go on beyond its ends, where it is a line or round.
fn open_nearest(curve: &Segment, p: Vec3) -> f64 {
    match &curve.curve {
        Curve::Spline(spline) => {
            let (low, high) = spline.domain();
            spline.nearest_between(p, low, high)
        }
        other => other.nearest(p),
    }
}

/// An edge moved onto its surfaces, by `most` at the farthest. A line stays a line and a circle a circle where that fits;
/// otherwise it becomes a spline through places on the surfaces.
pub(super) fn laid(way: &Way, surfaces: &[&Surface], most: f64) -> Option<Segment> {
    let place = |share: f64| met(way.at(share), surfaces, &[], most);
    let closed = way.ends[0] == way.ends[1] || (way.at(0.0) - way.at(1.0)).length() < PLAIN;
    let checks: Vec<Vec3> = (0..=8).map(|i| place(f64::from(i) / 8.0)).collect::<Option<_>>()?;
    let fits =
        |line: &Segment| checks.iter().all(|p| (line.curve.point(line.curve.nearest(*p)) - *p).length() <= PLAIN);
    match &way.curve.curve {
        Curve::Line { .. } => {
            let step = checks[8] - checks[0];
            let curve = Curve::Line { origin: checks[0], direction: step.unit()? };
            let line = Segment { curve, start: 0.0, end: step.length() };
            if fits(&line) {
                return Some(line);
            }
        }
        Curve::Circle { .. } => {
            let points = if closed { [checks[0], checks[3], checks[6]] } else { [checks[0], checks[4], checks[8]] };
            // Its parameter goes from the first point through the second one to the third
            if let Ok(curve) = Curve::circle_through(points) {
                let turn = std::f64::consts::TAU;
                let start = curve.nearest(points[0]);
                let [second, third] = [points[1], points[2]].map(|p| (curve.nearest(p) - start).rem_euclid(turn));
                let forward = second < third;
                let end = match (closed, forward) {
                    (true, true) => start + turn,
                    (true, false) => start - turn,
                    (false, true) => start + third,
                    (false, false) => start + third - turn,
                };
                let arc = Segment { curve, start, end };
                if fits(&arc) {
                    return Some(arc);
                }
            }
        }
        _ => {}
    }
    let count = (2 * way.looks()).max(48);
    let last = if closed { count - 1 } else { count };
    let points: Vec<Vec3> = (0..=last).map(|i| place(i as f64 / count as f64)).collect::<Option<_>>()?;
    let spline = Spline::fitted(&points, closed, [None; 2]).ok()?;
    let (start, end) = spline.domain();
    Some(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}
