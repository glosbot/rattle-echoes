// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places that lie on several surfaces and curves at once.

use geom::{Curve, Surface};
use num::{Vec3, solve};

/// A place this close to a surface or a curve lies on it, in millimetres.
pub(super) const ON: f64 = 1e-7;

/// What a place is held by.
#[derive(Clone, Copy)]
pub(super) enum Hold<'a> {
    On(&'a Surface),
    /// Where two surfaces only touch, the line on which they do.
    Along(&'a Curve),
    /// The plane through a place, across a direction of length 1.
    Across(Vec3, Vec3),
}

/// The place near `start` that lies on everything it is held by. `None` when there is none, or when it could still move.
///
/// Newton's method on the sum of the squared distances (Gauss and Newton): where a place lies on all of them it finds it
/// quickly, however many there are.
pub(super) fn settle(holds: &[Hold], start: Vec3) -> Option<Vec3> {
    let mut p = start;
    for _ in 0..60 {
        let mut matrix = [[0.0; 3]; 3];
        let mut right = [0.0; 3];
        let mut far: f64 = 0.0;
        let mut put = |n: Vec3, distance: f64| {
            let n = [n.x, n.y, n.z];
            for i in 0..3 {
                for k in 0..3 {
                    matrix[i][k] += n[i] * n[k];
                }
                right[i] -= n[i] * distance;
            }
            far = far.max(distance.abs());
        };
        for hold in holds {
            match hold {
                Hold::On(surface) => {
                    let foot = surface.nearest(p);
                    put(surface.normal(foot.u, foot.v)?, foot.distance);
                }
                Hold::Along(curve) => {
                    let at = curve.nearest(p);
                    let along = curve.tangent(at)?;
                    let off = p - curve.point(at);
                    let one = geom::Frame::around(p, along)?;
                    put(one.x, off.dot(one.x));
                    put(one.y, off.dot(one.y));
                }
                Hold::Across(through, along) => put(*along, (p - *through).dot(*along)),
            }
        }
        let [x, y, z] = solve(matrix, right)?;
        let step = Vec3::new(x, y, z);
        if !step.length().is_finite() || step.length() > 1e7 {
            return None;
        }
        p = p + step;
        if step.length() <= 1e-12 * (1.0 + p.length()) || (step.length() < 1e-9 && far < 1e-10) {
            break;
        }
    }
    let on = holds.iter().all(|hold| {
        let far = match hold {
            Hold::On(surface) => surface.nearest(p).distance.abs(),
            Hold::Along(curve) => (curve.point(curve.nearest(p)) - p).length(),
            Hold::Across(through, along) => (p - *through).dot(*along).abs(),
        };
        far <= ON
    });
    on.then_some(p)
}
