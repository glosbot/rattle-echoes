// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Facets for surfaces that wind around an axis.

use geom::SplineSurface;

/// The parameters u and v of a grid whose triangles stay within `distance` of the surface, as `SplineSurface::facets`
/// gives them, with the same number of steps between any two knots.
///
/// That function counts how far a facet is from the points with the same parameters. On a flank that winds around an
/// axis those glide along the surface, and it would ask for some twenty times as many facets. Here only what stands
/// across the surface counts, which is right to the second power of the steps, as is the other.
pub(crate) fn facets(surface: &SplineSurface, distance: f64) -> (Vec<f64>, Vec<f64>) {
    let knots = |knots: &[f64]| {
        let mut knots = knots.to_vec();
        knots.dedup();
        knots
    };
    let (knots_u, knots_v) = (knots(&surface.knots_u), knots(&surface.knots_v));
    let middles = |knots: &[f64]| -> Vec<(f64, f64)> {
        knots.windows(2).flat_map(|k| [0.1, 0.5, 0.9].map(|t| (k[0] + (k[1] - k[0]) * t, k[1] - k[0]))).collect()
    };
    let (places_u, places_v) = (middles(&knots_u), middles(&knots_v));
    // The bends in the length of a piece: along u, both ways, along v
    let [mut a, mut c, mut b] = [0.0f64; 3];
    for &(u, long_u) in &places_u {
        for &(v, long_v) in &places_v {
            let d = surface.derivatives(u, v);
            let Some(normal) = d.u.cross(d.v).unit() else { continue };
            a = a.max(d.uu.dot(normal).abs() * long_u * long_u);
            c = c.max(d.uv.dot(normal).abs() * long_u * long_v);
            b = b.max(d.vv.dot(normal).abs() * long_v * long_v);
        }
    }
    // With nu and nv steps a triangle is at most (a / nu^2 + 2 c / (nu nv) + b / nv^2) / 8 away
    let allowed = 8.0 * distance * 0.9;
    // The fewest facets when both ways take the same share
    let share = if a > 0.0 && b > 0.0 { (2.0 + 2.0 * c / (a * b).sqrt()) / allowed } else { 0.0 };
    let nu = (a * share).sqrt().ceil().max(1.0);
    // What is left for v: b / nv^2 + 2 c / (nu nv) = rest
    let rest = (allowed - a / (nu * nu)).max(allowed / 4.0);
    let half = c / nu;
    let nv = ((half + (half * half + b * rest).sqrt()) / rest).ceil().max(1.0);
    let steps = |knots: &[f64], count: f64| {
        let mut all = vec![knots[0]];
        for pair in knots.windows(2) {
            let inner = (1..count as usize).map(|k| pair[0] + (pair[1] - pair[0]) * k as f64 / count);
            all.extend(inner.chain([pair[1]]));
        }
        all
    };
    (steps(&knots_u, nu), steps(&knots_v, nv))
}
