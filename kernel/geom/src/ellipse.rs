// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The nearest point and the length of an ellipse. The nearest point has no formula, but it is the root of a function
//! that falls steadily.

use crate::angle::angle;
use num::Vec2;
use std::f64::consts::{FRAC_PI_2, PI};

/// The parameters of the points that are nearer to `p` than their neighbours on the ellipse, the nearest one first.
/// Close to the major axis there are two, elsewhere the same one stands twice.
pub(crate) fn nearest(a: f64, b: f64, p: Vec2) -> [f64; 2] {
    if a < b {
        // The same ellipse with its axes exchanged.
        return nearest(b, a, Vec2::new(p.y, p.x)).map(|t| {
            let (sin, cos) = t.sin_cos();
            angle(sin, cos)
        });
    }
    // Computed in the quadrant where both coordinates are positive.
    let back = |cos: f64, sin: f64| angle(if p.x < 0.0 { -cos } else { cos }, if p.y < 0.0 { -sin } else { sin });
    let (x, y) = (a * p.x.abs(), b * p.y.abs());
    let c = (a - b) * (a + b);
    if y == 0.0 {
        // On the major axis: two points beside it, or its end.
        if x >= c {
            return [back(1.0, 0.0); 2];
        }
        let cos = x / c;
        let sin = ((1.0 - cos) * (1.0 + cos)).sqrt();
        return [back(cos, sin), back(cos, -sin)];
    }
    // The nearest point (a cos t, b sin t) has cos t = x / (s + c) and sin t = y / s with one s > 0.
    let s = root(x, y, c, y.max(x - c));
    let first = back(x / (s + c), y / s);
    // The one across the major axis has an s between 0 and the place in (-c, 0) where the function is lowest.
    if x == 0.0 {
        return [first, if y < c { back(0.0, -1.0) } else { first }];
    }
    let ratio = (x / y).cbrt();
    let lowest = -c / (1.0 + ratio * ratio);
    if c == 0.0 || excess(x, y, c, lowest).0 >= 0.0 {
        return [first; 2];
    }
    let s = root(x, y, c, -y);
    [first, back(x / (s + c), y / s)]
}

/// cos² + sin² - 1 for this s, and its derivative.
fn excess(x: f64, y: f64, c: f64, s: f64) -> (f64, f64) {
    let (cos, sin) = (x / (s + c), y / s);
    (cos * cos + sin * sin - 1.0, -2.0 * (cos * cos / (s + c) + sin * sin / s))
}

/// Newton's method from a start where the excess is not negative. Its curve bends upwards, so every step goes towards
/// the root and none beyond it.
fn root(x: f64, y: f64, c: f64, start: f64) -> f64 {
    let mut s = start;
    for _ in 0..100 {
        let (value, slope) = excess(x, y, c, s);
        let next = s - value / slope;
        if value <= 0.0 || next == s || !next.is_finite() {
            break;
        }
        s = next;
    }
    s
}

/// The length of the ellipse (a cos t, b sin t) from one t to another, negative when `to` is the smaller one.
pub(crate) fn length(a: f64, b: f64, from: f64, to: f64) -> f64 {
    // Counted from the end of the minor axis, where it is the elliptic integral of the second kind.
    let quarter = integral(a, b, FRAC_PI_2);
    let whole = |t: f64| {
        let half_turns = ((t - FRAC_PI_2) / PI).round();
        2.0 * half_turns * quarter + integral(a, b, t - FRAC_PI_2 - half_turns * PI)
    };
    whole(to) - whole(from)
}

/// The integral of √(a² cos² + b² sin²) from 0 to an angle of at most a quarter turn, after B. C. Carlson,
/// "Numerical computation of real or complex elliptic integrals" (1995).
fn integral(a: f64, b: f64, angle: f64) -> f64 {
    let (sin, cos) = angle.sin_cos();
    let ratio = b / a;
    let (mut x, mut y, mut z) = (cos * cos, cos * cos + ratio * ratio * sin * sin, 1.0f64);
    let (mut sum, mut share) = (0.0, 1.0);
    // Each round brings the three numbers four times closer together; what is left at the end is a short series.
    loop {
        let mean = (x + y + 3.0 * z) / 5.0;
        let middle = (x + y + z) / 3.0;
        let apart = (x - middle).abs().max((y - middle).abs()).max((z - middle).abs());
        // Numbers that are too large to compute with never come together
        if apart < 1e-3 * middle || !apart.is_finite() {
            let first = first_series((middle - x) / middle, (middle - y) / middle) / middle.sqrt();
            let second = 3.0 * sum + share * second_series((mean - x) / mean, (mean - y) / mean) / (mean * mean.sqrt());
            let m = (1.0 - ratio) * (1.0 + ratio);
            return a * sin * (first - m / 3.0 * sin * sin * second);
        }
        let (rx, ry, rz) = (x.sqrt(), y.sqrt(), z.sqrt());
        let step = rx * ry + ry * rz + rz * rx;
        sum += share / (rz * (z + step));
        share /= 4.0;
        (x, y, z) = ((x + step) / 4.0, (y + step) / 4.0, (z + step) / 4.0);
    }
}

fn first_series(x: f64, y: f64) -> f64 {
    let z = -x - y;
    let (e2, e3) = (x * y - z * z, x * y * z);
    1.0 - e2 / 10.0 + e3 / 14.0 + e2 * e2 / 24.0 - 3.0 * e2 * e3 / 44.0
}

fn second_series(x: f64, y: f64) -> f64 {
    let z = -(x + y) / 3.0;
    let (xy, zz) = (x * y, z * z);
    let (e2, e3) = (xy - 6.0 * zz, (3.0 * xy - 8.0 * zz) * z);
    let (e4, e5) = (3.0 * (xy - zz) * zz, xy * zz * z);
    1.0 - 3.0 * e2 / 14.0 + e3 / 6.0 + 9.0 * e2 * e2 / 88.0 - 3.0 * e4 / 22.0 - 9.0 * e2 * e3 / 52.0 + 3.0 * e5 / 26.0
}
