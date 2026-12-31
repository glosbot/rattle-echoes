// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The little that reading needs to know about splines: points on them, and other curves written as splines, exactly.

use geom::{Frame, Spline, SplineSurface};
use num::Vec3;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

/// The highest degree that is taken, as in OpenCascade.
const MAX_DEGREE: usize = 25;
/// Knots and weights are smaller than this, and weights larger than one part in it: computing with them stays finite.
const LARGE: f64 = 1e100;

/// Knots as a file gives them, each once with its count, written out as often as they count.
pub fn knots(degree: usize, points: usize, counts: &[usize], values: &[f64]) -> Result<Vec<f64>, &'static str> {
    if degree == 0 || degree > MAX_DEGREE {
        return Err("the degree of a spline should be between 1 and 25");
    }
    if points <= degree {
        return Err("a spline needs more points than its degree");
    }
    if counts.len() != values.len() || counts.iter().sum::<usize>() != points + degree + 1 {
        return Err("the knots of a spline do not fit its points");
    }
    if (1..values.len()).any(|i| values[i - 1] >= values[i]) {
        return Err("the knots of a spline do not rise");
    }
    if values.iter().any(|value| value.abs() >= LARGE) {
        return Err("the knots of a spline are too large");
    }
    // More would tear the curve apart, or leave a point without any effect
    let last = counts.len() - 1;
    if counts.iter().enumerate().any(|(i, &n)| n == 0 || n > degree + usize::from(i == 0 || i == last)) {
        return Err("a knot of a spline counts too often");
    }
    let mut result = Vec::new();
    for (&count, &value) in counts.iter().zip(values) {
        result.extend(std::iter::repeat_n(value, count));
    }
    Ok(result)
}

/// The knots of a spline of a kind that does not write them down, because its name says them: the pieces of a
/// `BEZIER_CURVE` meet in every `degree`-th point, a `UNIFORM_CURVE` has steps of 1 everywhere, and a `QUASI_UNIFORM_CURVE`
/// begins and ends in its first and last point.
pub fn even_knots(kind: &str, degree: usize, points: usize) -> Result<Vec<f64>, &'static str> {
    if degree == 0 || degree > MAX_DEGREE {
        return Err("the degree of a spline should be between 1 and 25");
    }
    if points <= degree {
        return Err("a spline needs more points than its degree");
    }
    if kind.starts_with("UNIFORM") {
        return Ok((0..=points + degree).map(|i| i as f64 - degree as f64).collect());
    }
    let (inner, times) = if kind.starts_with("BEZIER") {
        if !(points - 1).is_multiple_of(degree) {
            return Err("the points of these pieces do not fit their degree");
        }
        ((points - 1) / degree - 1, degree)
    } else {
        (points - degree - 1, 1)
    };
    let mut knots = vec![0.0; degree + 1];
    for i in 1..=inner {
        knots.extend(std::iter::repeat_n(i as f64, times));
    }
    knots.extend(std::iter::repeat_n((inner + 1) as f64, degree + 1));
    Ok(knots)
}

/// Weights that are all the same change nothing, so they are left out.
pub fn weights(weights: Vec<f64>, points: usize) -> Result<Vec<f64>, &'static str> {
    if weights.len() != points {
        return Err("a spline needs one weight for each point");
    }
    if weights.iter().any(|&w| w <= 0.0) {
        return Err("the weights of a spline should be more than 0");
    }
    if weights.iter().any(|&w| w >= LARGE || w <= 1.0 / LARGE) {
        return Err("the weights of a spline are too large or too small");
    }
    Ok(if weights.iter().all(|&w| w == weights[0]) { Vec::new() } else { weights })
}

pub fn domain(spline: &Spline) -> (f64, f64) {
    (spline.knots[spline.degree], spline.knots[spline.points.len()])
}

/// The point at t and the first derivative.
pub fn point(spline: &Spline, t: f64) -> (Vec3, Vec3) {
    let (degree, knots) = (spline.degree, &spline.knots);
    let step = degree + knots[degree + 1..spline.points.len()].partition_point(|&knot| knot <= t);
    // De Boor's way, with the weights as a fourth coordinate
    let weight = |i: usize| {
        if spline.weights.is_empty() { 1.0 } else { spline.weights[i] }
    };
    let mut row: Vec<(Vec3, f64)> = (step - degree..=step).map(|i| (spline.points[i] * weight(i), weight(i))).collect();
    let mut slope = (Vec3::ZERO, 0.0);
    for round in 1..=degree {
        if round == degree {
            let share = degree as f64 / (knots[step + 1] - knots[step]);
            slope = ((row[1].0 - row[0].0) * share, (row[1].1 - row[0].1) * share);
        }
        for i in 0..=degree - round {
            let from = knots[step + i + round - degree];
            let share = (t - from) / (knots[step + i + 1] - from);
            row[i] = (row[i].0 * (1.0 - share) + row[i + 1].0 * share, row[i].1 * (1.0 - share) + row[i + 1].1 * share);
        }
    }
    let (p, w) = row[0];
    let p = p / w;
    (p, (slope.0 - p * slope.1) / w)
}

/// The parameter of the nearest point: the best of many samples, then Newton's method.
pub fn nearest(spline: &Spline, p: Vec3) -> f64 {
    let (first, last) = domain(spline);
    let mut best = (f64::INFINITY, first);
    let samples = 4 * (spline.degree + 1);
    for i in spline.degree..spline.points.len() {
        let (from, to) = (spline.knots[i], spline.knots[i + 1]);
        if from < to {
            for k in 0..=samples {
                let t = from + (to - from) * k as f64 / samples as f64;
                let distance = (point(spline, t).0 - p).length();
                if distance < best.0 {
                    best = (distance, t);
                }
            }
        }
    }
    for _ in 0..50 {
        let (at, slope) = point(spline, best.1);
        let square = slope.dot(slope);
        if square == 0.0 {
            break;
        }
        let mut step = (p - at).dot(slope) / square;
        let mut better = false;
        for _ in 0..20 {
            let t = (best.1 + step).clamp(first, last);
            let distance = (point(spline, t).0 - p).length();
            if distance < best.0 {
                best = (distance, t);
                better = true;
                break;
            }
            step *= 0.5;
        }
        if !better {
            break;
        }
    }
    best.1
}

/// The piece of the hyperbola x a cosh t + y b sinh t between two parameters.
pub fn hyperbola(frame: &Frame, a: f64, b: f64, from: f64, to: f64) -> Spline {
    // Each step is a conic with a weight of cosh(half its length) at most
    let steps = (to - from).abs().ceil().max(1.0) as usize;
    let half = (to - from) / steps as f64 * 0.5;
    let at = |t: f64, scale: f64| frame.origin + frame.x * (a * t.cosh() * scale) + frame.y * (b * t.sinh() * scale);
    let (mut points, mut weights) = (vec![at(from, 1.0)], vec![1.0]);
    for i in 0..steps {
        let begin = from + 2.0 * half * i as f64;
        points.push(at(begin + half, 1.0 / half.cosh()));
        points.push(at(if i + 1 == steps { to } else { begin + 2.0 * half }, 1.0));
        weights.extend([half.cosh(), 1.0]);
    }
    let mut knots = vec![0.0];
    for i in 0..=steps {
        knots.extend([i as f64, i as f64]);
    }
    knots.push(steps as f64);
    Spline { degree: 2, knots, points, weights }
}

/// The nine points and weights of a whole turn: for each the angle in eighths, how far out it lies, and its weight.
fn turn() -> [(f64, f64, f64, f64); 9] {
    let s = FRAC_1_SQRT_2;
    let (on, out) = ((1.0, 1.0), (1.0 / s, s));
    let row = |x: f64, y: f64, kind: (f64, f64)| (x, y, kind.0, kind.1);
    [
        row(1.0, 0.0, on),
        row(s, s, out),
        row(0.0, 1.0, on),
        row(-s, s, out),
        row(-1.0, 0.0, on),
        row(-s, -s, out),
        row(0.0, -1.0, on),
        row(s, -s, out),
        row(1.0, 0.0, on),
    ]
}

fn turn_knots() -> Vec<f64> {
    [0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0].iter().map(|k| k * FRAC_PI_2).collect()
}

/// A whole ellipse. It begins at x like the ellipse itself; in between, the parameters differ from its angles.
pub fn ellipse(frame: &Frame, a: f64, b: f64) -> Spline {
    let points =
        turn().iter().map(|&(x, y, out, _)| frame.origin + frame.x * (a * x * out) + frame.y * (b * y * out)).collect();
    Spline { degree: 2, knots: turn_knots(), points, weights: turn().iter().map(|t| t.3).collect() }
}

/// What a curve sweeps when it is pushed along a direction, from `low` to `high`. The curve is u.
pub fn extrusion(curve: &Spline, direction: Vec3, low: f64, high: f64) -> SplineSurface {
    let mut points = Vec::new();
    let mut weights = Vec::new();
    for (i, &p) in curve.points.iter().enumerate() {
        points.extend([p + direction * low, p + direction * high]);
        if !curve.weights.is_empty() {
            weights.extend([curve.weights[i]; 2]);
        }
    }
    let knots_v = vec![low, low, high, high];
    SplineSurface { degree_u: curve.degree, degree_v: 1, knots_u: curve.knots.clone(), knots_v, points, weights }
}

/// What a curve sweeps in a whole turn around an axis. The turn is u, the curve is v.
pub fn revolution(curve: &Spline, origin: Vec3, axis: Vec3) -> SplineSurface {
    let mut points = Vec::new();
    let mut weights = Vec::new();
    for (x, y, out, weight) in turn() {
        for (i, &p) in curve.points.iter().enumerate() {
            let foot = origin + axis * (p - origin).dot(axis);
            let arm = p - foot;
            points.push(foot + arm * (x * out) + axis.cross(arm) * (y * out));
            weights.push(weight * if curve.weights.is_empty() { 1.0 } else { curve.weights[i] });
        }
    }
    SplineSurface {
        degree_u: 2,
        degree_v: curve.degree,
        knots_u: turn_knots(),
        knots_v: curve.knots.clone(),
        points,
        weights,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        Frame::new(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 1.0, 0.2), Vec3::X).unwrap()
    }

    #[test]
    fn a_hyperbola_stays_one() {
        let spline = hyperbola(&frame(), 2.0, 0.5, -1.3, 2.1);
        let (first, last) = domain(&spline);
        for i in 0..=50 {
            let p = frame().local(point(&spline, first + (last - first) * i as f64 / 50.0).0);
            assert!(((p.x / 2.0).powi(2) - (p.y / 0.5).powi(2) - 1.0).abs() < 1e-12 && p.z.abs() < 1e-14, "{p:?}");
        }
    }

    #[test]
    fn an_ellipse_stays_one() {
        let spline = ellipse(&frame(), 2.0, 0.5);
        for i in 0..=50 {
            let p = frame().local(point(&spline, FRAC_PI_2 * 4.0 * i as f64 / 50.0).0);
            assert!(((p.x / 2.0).powi(2) + (p.y / 0.5).powi(2) - 1.0).abs() < 1e-14 && p.z.abs() < 1e-14, "{p:?}");
        }
    }

    #[test]
    fn slope_and_nearest_agree() {
        let spline = ellipse(&frame(), 2.0, 0.5);
        // 51 pieces: at the quarters the slope has a bend, and a difference across it is not the slope
        for i in 1..51 {
            let t = FRAC_PI_2 * 4.0 * i as f64 / 51.0;
            let (p, slope) = point(&spline, t);
            let numeric = (point(&spline, t + 1e-6).0 - point(&spline, t - 1e-6).0) * 5e5;
            assert!((slope - numeric).length() < 1e-8, "{t}");
            assert!((nearest(&spline, p) - t).abs() < 1e-7, "{t}");
        }
    }
}
