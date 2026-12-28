// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Arrows that stand on the front of a surface body, read from the body itself.

use crate::draw::{arrow, together};
use echoes_kernel::{Body, Error, Result, Shapes, Vec3};

/// One arrow at each of the wanted places on the surface: it starts at the foot of the place on the nearest triangle and
/// points out of the front.
pub(super) fn arrows(shapes: &mut Shapes, sheet: &Body, places: &[Vec3], length: f64, thick: f64) -> Result<Body> {
    let mut all = Vec::new();
    for place in places {
        let mut best: Option<(f64, Vec3, Vec3)> = None;
        for corners in &sheet.mesh.triangles {
            let [a, b, c] = corners.map(|i| sheet.mesh.points[i as usize]);
            let Some(out) = (b - a).cross(c - a).unit() else { continue };
            let off = (*place - a).dot(out);
            let foot = *place - out * off;
            let inside = [(a, b), (b, c), (c, a)].iter().all(|(p, q)| (*q - *p).cross(foot - *p).dot(out) >= -1e-6);
            if inside && best.is_none_or(|(least, ..)| off.abs() < least) {
                best = Some((off.abs(), foot, out));
            }
        }
        let (_, from, out) = best.ok_or_else(|| Error::argument("no triangle of the surface lies at this place"))?;
        all.push(arrow(shapes, from, from + out * length, thick)?);
    }
    together(&all)
}
