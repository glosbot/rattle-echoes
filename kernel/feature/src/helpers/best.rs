// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The plane that lies best between points, and the one in which edges lie.

use super::{MEETS, frame, mm, sound};
use crate::checks::finite;
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::{PI, TAU};

/// Beside the largest spread of the points, a spread this small is rounding, as a part of it. Spreads are squares: along the
/// line itself this is a millionth.
const NOTHING: f64 = 1e-12;
/// So many times `plane_of_edges` shifts its weights before it says that it cannot decide.
const ROUNDS: usize = 4000;

/// The plane with the smallest sum of squared distances, and the largest distance that is left. Its origin is the middle of
/// the points, x runs where they reach farthest, and the largest component of the normal is positive.
///
/// Refused: fewer than three points, points on one line, and points that spread equally in two directions of which one
/// would be the normal, like the corners of a cube: there many planes are equally good.
pub fn best_plane(points: &[Vec3]) -> Result<(Frame, f64)> {
    let plane = fitted(points, &vec![1.0; points.len()], false)?.0;
    let far = points.iter().map(|p| height(&plane, *p).abs()).fold(0.0, f64::max);
    Ok((plane, far))
}

/// The plane in which all edges lie, with no place of them more than `limit` millimetres beside it. `None` when no plane
/// holds them all. When the best plane by squares goes beyond the limit, planes with a smaller largest distance are looked
/// for, so `None` means that there is none.
///
/// The normal is as in `best_plane`. Refused: edges that lie on one line, which many planes hold.
pub fn plane_of_edges(edges: &[Segment], limit: f64) -> Result<Option<Frame>> {
    if edges.is_empty() || !(limit >= 0.0 && limit.is_finite()) {
        return Err(Error::argument("a plane of edges needs at least one edge and a limit of 0 mm or more"));
    }
    // What rounding leaves on exact edges, so that a limit of 0 can be kept
    let size = edges.iter().map(Segment::length).fold(0.0, f64::max);
    let limit = limit.max(NOTHING * size).max(1e-9);
    let mut points: Vec<Vec3> = edges.iter().flat_map(places).collect();
    let mut weights = vec![1.0; points.len()];
    for _ in 0..ROUNDS {
        let (plane, mean) = fitted(&points, &weights, true)?;
        // No plane has a smaller mean with these weights, and the largest distance is never below the mean
        if mean > limit * (1.0 + 1e-9) {
            return Ok(None);
        }
        let mut worst = (0.0, points[0]);
        for edge in edges {
            for (height, t) in heights(edge, &plane) {
                if height.abs() > worst.0 {
                    worst = (height.abs(), edge.curve.point(t));
                }
            }
        }
        if worst.0 <= limit {
            return Ok(Some(plane));
        }
        // The way of C. L. Lawson (1961) to the smallest largest distance: each weight grows with its distance
        let total: f64 = points.iter().zip(&weights).map(|(p, w)| w * height(&plane, *p).abs()).sum();
        if !points.iter().any(|p| (*p - worst.1).length() <= 1e-3 * size) {
            points.push(worst.1);
            weights.push(1.0 / points.len() as f64);
            continue;
        }
        if total <= 0.0 {
            weights.iter_mut().for_each(|w| *w = 1.0);
            points.push(worst.1);
            weights.push(1.0);
            continue;
        }
        for (p, w) in points.iter().zip(&mut weights) {
            *w *= height(&plane, *p).abs() / total;
        }
    }
    Err(Error::limit(format!("whether a plane holds the edges within {limit} mm stays open")))
}

fn height(plane: &Frame, p: Vec3) -> f64 {
    (p - plane.origin).dot(plane.z)
}

/// The best plane for weighted points, and the root of the weighted mean of the squared distances from it.
/// `any`: one of several planes that are equally good will do.
fn fitted(points: &[Vec3], weights: &[f64], any: bool) -> Result<(Frame, f64)> {
    if points.len() < 3 {
        return Err(Error::refused(format!("a plane between {} points: three or more settle one", points.len())));
    }
    if !points.iter().all(|p| finite(*p)) {
        return Err(Error::argument("a plane between points that are not finite"));
    }
    let total: f64 = weights.iter().sum();
    let middle = |around: Vec3| {
        let sum = points.iter().zip(weights).fold(Vec3::ZERO, |sum, (p, w)| sum + (*p - around) * *w);
        around + sum / total
    };
    // The second round takes away what the first one lost far from the origin
    let centre = middle(middle(points[0]));
    let mut spread = [[0.0; 3]; 3];
    for (p, w) in points.iter().zip(weights) {
        let d = *p - centre;
        let d = [d.x, d.y, d.z];
        for (i, row) in spread.iter_mut().enumerate() {
            for (j, sum) in row.iter_mut().enumerate() {
                *sum += w * d[i] * d[j];
            }
        }
    }
    let (values, ways) = eigen(spread);
    let widths = values.map(|value| (value.max(0.0) / total).sqrt());
    if values[1] <= NOTHING * values[2] || widths[1] <= MEETS / 10.0 {
        let text = format!("the points lie within {} mm of one line, and many planes go through that", mm(widths[1]));
        return Err(Error::refused(text));
    }
    if !any && values[1] - values[0] <= 1e-9 * values[2] {
        let text = format!("the points spread by {} mm in two directions: no single plane lies best", mm(widths[1]));
        return Err(Error::refused(text));
    }
    let normal = ways[0];
    let largest = [normal.x, normal.y, normal.z].into_iter().fold(0.0f64, |a, b| if b.abs() > a.abs() { b } else { a });
    let plane = frame(centre, normal * largest.signum(), ways[2])?;
    sound(&plane)?;
    let squares: f64 = points.iter().zip(weights).map(|(p, w)| w * height(&plane, *p).powi(2)).sum();
    Ok((plane, (squares / total).sqrt()))
}

/// The eigenvalues of a symmetric matrix, the smallest first, and their directions of length 1, by the rotations of
/// C. Jacobi (1846).
fn eigen(mut a: [[f64; 3]; 3]) -> ([f64; 3], [Vec3; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..30 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if a[p][q] == 0.0 {
                continue;
            }
            let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = if theta.is_finite() { theta.signum() / (theta.abs() + theta.hypot(1.0)) } else { 0.0 };
            let c = 1.0 / t.hypot(1.0);
            let s = t * c;
            for row in a.iter_mut().chain(v.iter_mut()) {
                (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
            }
            let (first, second) = (a[p], a[q]);
            for k in 0..3 {
                a[p][k] = c * first[k] - s * second[k];
                a[q][k] = s * first[k] + c * second[k];
            }
            (a[p][q], a[q][p]) = (0.0, 0.0);
        }
    }
    let mut all: [(f64, Vec3); 3] = std::array::from_fn(|i| (a[i][i], Vec3::new(v[0][i], v[1][i], v[2][i])));
    all.sort_by(|x, y| x.0.total_cmp(&y.0));
    (all.map(|x| x.0), all.map(|x| x.1))
}

/// Parameters that show where an edge runs: its ends, and between them as many as its bends need.
fn stops(edge: &Segment) -> Vec<f64> {
    let count = match &edge.curve {
        Curve::Line { .. } => 1,
        Curve::Circle { .. } | Curve::Ellipse { .. } => {
            4 + ((edge.end - edge.start).abs() / TAU * 16.0).ceil() as usize
        }
        Curve::Spline(spline) => 8 * spline.degree,
    };
    let mut ends = vec![edge.start, edge.end];
    if let Curve::Spline(spline) = &edge.curve {
        let inside = |t: &&f64| **t > edge.start.min(edge.end) && **t < edge.start.max(edge.end);
        ends.extend(spline.knots.iter().filter(inside));
        ends.sort_by(f64::total_cmp);
        ends.dedup();
    }
    let between =
        ends.windows(2).flat_map(|pair| (0..count).map(|k| pair[0] + (pair[1] - pair[0]) * k as f64 / count as f64));
    let mut all: Vec<f64> = between.collect();
    all.extend(ends.last());
    all
}

fn places(edge: &Segment) -> Vec<Vec3> {
    stops(edge).into_iter().map(|t| edge.curve.point(t)).collect()
}

/// The lowest and the highest place of an edge over a plane, each with its parameter.
pub(super) fn heights(edge: &Segment, plane: &Frame) -> [(f64, f64); 2] {
    let at = |t: f64| (height(plane, edge.curve.point(t)), t);
    let mut found = vec![at(edge.start), at(edge.end)];
    match &edge.curve {
        Curve::Line { .. } => {}
        Curve::Circle { .. } | Curve::Ellipse { .. } => {
            // The height is a sum of a cosine and a sine: one top, and the lowest place half a turn on
            let middle = height(plane, (edge.curve.point(0.0) + edge.curve.point(PI)) * 0.5);
            let [cos, sin] = [0.0, PI / 2.0].map(|t| at(t).0 - middle);
            let low = edge.start.min(edge.end);
            for top in [sin.atan2(cos), sin.atan2(cos) + PI] {
                let t = low + (top - low).rem_euclid(TAU);
                if t < edge.start.max(edge.end) {
                    found.push(at(t));
                }
            }
        }
        Curve::Spline(_) => {
            let all: Vec<(f64, f64)> = stops(edge).into_iter().map(at).collect();
            found.extend(&all);
            for three in all.windows(3) {
                let sign = if three[1].0 >= three[0].0.max(three[2].0) {
                    1.0
                } else if three[1].0 <= three[0].0.min(three[2].0) {
                    -1.0
                } else {
                    continue;
                };
                let (mut from, mut to) = (three[0].1, three[2].1);
                for _ in 0..60 {
                    let (one, two) = (from + (to - from) / 3.0, to - (to - from) / 3.0);
                    if sign * at(one).0 > sign * at(two).0 { to = two } else { from = one }
                }
                found.push(at((from + to) * 0.5));
            }
        }
    }
    let by_height = |a: &&(f64, f64), b: &&(f64, f64)| a.0.total_cmp(&b.0);
    let (low, high) = (found.iter().min_by(by_height), found.iter().max_by(by_height));
    [low.copied().unwrap_or(found[0]), high.copied().unwrap_or(found[0])]
}
