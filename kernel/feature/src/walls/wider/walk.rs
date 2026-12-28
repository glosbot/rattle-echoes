// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The straightest way on a surface.

use geom::{Derivatives, Surface};
use num::Vec3;

/// Into so many steps a way is divided. On a cone, a ring or a spline with the smallest radius r the end of a way with
/// the length s lies about r (s / r)⁵ / 10⁹ beside the true one.
const STEPS: usize = 64;

/// The places along a way that starts at the parameters `from`, at first in the direction `way`, and bends only with
/// the surface, neither to the left nor to the right. The first one is the start, the last one is `distance`
/// millimetres away. `None` where the surface has no direction, and beyond the border of a spline.
pub(super) fn walk(surface: &Surface, from: (f64, f64), way: Vec3, distance: f64) -> Option<Vec<Vec3>> {
    let start = surface.derivatives(from.0, from.1);
    // Speed on the surface stays as it is when the way speeds up only across it
    let change = |[u, v, a, b]: [f64; 4]| -> Option<[f64; 4]> {
        let d = surface.derivatives(u, v);
        let [x, y] = along(&d, d.uu * (a * a) + d.uv * (2.0 * a * b) + d.vv * (b * b))?;
        Some([a, b, -x, -y])
    };
    let go = |a: [f64; 4], b: [f64; 4], by: f64| [0, 1, 2, 3].map(|i| a[i] + b[i] * by);
    let [a, b] = along(&start, way)?;
    let mut state = [from.0, from.1, a, b];
    let step = distance / STEPS as f64;
    let mut places = vec![start.point];
    for i in 1..=STEPS {
        match surface {
            // These two ways have a formula, and no pole of the parameters stands in their way
            Surface::Plane { .. } => places.push(start.point + way * (step * i as f64)),
            Surface::Sphere { frame, radius } => {
                let (sin, cos) = (step * i as f64 / radius).sin_cos();
                places.push(frame.origin + (start.point - frame.origin) * cos + way * (radius * sin));
            }
            _ => {
                // Runge and Kutta, fourth order
                let one = change(state)?;
                let two = change(go(state, one, step / 2.0))?;
                let three = change(go(state, two, step / 2.0))?;
                let four = change(go(state, three, step))?;
                let mean = [0, 1, 2, 3].map(|i| (one[i] + 2.0 * two[i] + 2.0 * three[i] + four[i]) / 6.0);
                state = go(state, mean, step);
                if !holds(surface, state[0], state[1]) {
                    return None;
                }
                places.push(surface.point(state[0], state[1]));
            }
        }
    }
    Some(places)
}

/// A direction as steps of u and v, without what of it leads out of the surface.
fn along(d: &Derivatives, way: Vec3) -> Option<[f64; 2]> {
    let (e, f, g) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v));
    let (a, b) = (way.dot(d.u), way.dot(d.v));
    let square = e * g - f * f;
    (square > 1e-12 * e * g).then(|| [(a * g - b * f) / square, (b * e - a * f) / square])
}

/// Is there a surface at these parameters?
fn holds(surface: &Surface, u: f64, v: f64) -> bool {
    match surface {
        Surface::Spline(net) => {
            let inside = |t: f64, (low, high): (f64, f64)| (low..=high).contains(&t);
            (net.is_closed_u() && u.is_finite() || inside(u, net.domain_u()))
                && (net.is_closed_v() && v.is_finite() || inside(v, net.domain_v()))
        }
        // Behind its tip another cone begins
        Surface::Cone { radius, half_angle, .. } => u.is_finite() && radius + v * half_angle.tan() > 0.0,
        _ => u.is_finite() && v.is_finite(),
    }
}
