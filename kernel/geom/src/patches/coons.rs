// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Patches from their border alone: Coons' surface (S. A. Coons, Surfaces for computer-aided design of space forms, MIT
//! 1967), which adds the surfaces of lines in both directions and takes away what both have.

use super::mixed::Mixed;
use super::refit::refused;
use crate::spline::make::alike;
use crate::spline::net::{Rows, Weighted};
use crate::{Curve, Segment, Spline, SplineSurface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// Ends of neighbouring borders may be so far apart, in millimetres: what two surfaces may differ and still be the same.
pub const TOUCH: f64 = 1e-6;

/// How a patch goes over from one border to the one across.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    /// Evenly: the flattest of the three. Borders of a bilinear surface or a plane give that surface.
    Even,
    /// With the cubic 3v² - 2v³. The derivatives across a border depend on the ends of its two neighbours alone, so
    /// patches of a net of curves that go through its nodes smoothly meet smoothly.
    Smooth,
    /// Inside, the points of the net are the means of both surfaces of lines; the borders stay exact. The fullest of the
    /// three. The inside depends on how the borders are written, not only on their shape.
    Mean,
}

/// The borders in walking order, each from the end of the one before it to the start of the next.
pub(super) fn walked(sides: &[Segment]) -> Result<Vec<Segment>> {
    if sides.len() < 2 {
        return Err(Error::refused("a border needs two curves"));
    }
    let apart = |a: Vec3, b: Vec3| (a - b).length();
    let mut all = sides.to_vec();
    // The first one is turned when only its start touches the second
    let next = [sides[1].start_point(), sides[1].end_point()];
    let near = |p: Vec3| apart(p, next[0]).min(apart(p, next[1]));
    if near(sides[0].end_point()) > TOUCH && near(sides[0].start_point()) <= TOUCH {
        all[0] = sides[0].reversed();
    }
    for i in 1..all.len() {
        let end = all[i - 1].end_point();
        if apart(all[i].start_point(), end) > apart(all[i].end_point(), end) {
            all[i] = all[i].reversed();
        }
    }
    for i in 0..all.len() {
        let gap = apart(all[i].end_point(), all[(i + 1) % all.len()].start_point());
        if gap.is_nan() || gap > TOUCH {
            return Err(Error::refused(format!("the border is open: {gap:.6} mm behind curve {}", i + 1)));
        }
    }
    Ok(all)
}

/// The surface in a border of two, three or four curves. All borders are met exactly, and nothing is known but the
/// borders. The curves are given in their order around the patch, each in any direction; their ends meet within `TOUCH`.
///
/// u runs along the first curve from 0 to 1, v away from it. With three curves the side across the first one is the point
/// where the two others meet; with two curves the surface goes from one to the other and has a tip at both ends.
///
/// With arcs the surface has weights. Refused: an open border, more than four curves, curves without a length.
pub fn coons(sides: &[Segment], blend: Blend) -> Result<SplineSurface> {
    if sides.len() > 4 {
        return Err(Error::refused("a patch of this kind has at most four sides; `filled` takes any number"));
    }
    let walked = walked(sides)?;
    let point =
        |p: Vec3| Spline { degree: 1, knots: vec![0.0, 0.0, 1.0, 1.0], points: vec![p; 2], weights: Vec::new() };
    let along = |i: usize| walked[i].to_spline();
    let back = |i: usize| walked[i].to_spline().reversed();
    // Below and above run along u, left and right along v
    let (below, right, above, left) = match walked.len() {
        2 => (along(0), point(walked[1].start_point()), back(1), point(walked[0].start_point())),
        3 => (along(0), along(1), point(walked[2].start_point()), back(2)),
        _ => (along(0), along(1), back(2), back(3)),
    };
    let flat = |spline: &Spline| spline.points.iter().all(|p| (*p - spline.points[0]).length() < TOUCH);
    if flat(&below) || (walked.len() > 2 && (flat(&right) || flat(&left))) || (walked.len() != 3 && flat(&above)) {
        return Err(Error::refused("a border curve has no length"));
    }
    four(&[below, above], &[left, right], blend)
}

/// The patch between two curves along u and two along v, all running the same way.
pub(super) fn four(along_u: &[Spline; 2], along_v: &[Spline; 2], blend: Blend) -> Result<SplineSurface> {
    let weighted = along_u.iter().chain(along_v).any(|curve| !curve.weights.is_empty());
    let pair = |curves: &[Spline; 2]| -> Result<[Rows; 2]> {
        let own = [ends_of_one(&curves[0])?, ends_of_one(&curves[1])?];
        let mut rows = alike(&own).map_err(refused)?.into_iter();
        match (rows.next(), rows.next()) {
            (Some(a), Some(b)) => Ok([a, b]),
            _ => Err(Error::broken("two curves did not stay two")),
        }
    };
    let (us, vs) = (pair(along_u)?, pair(along_v)?);
    // The way from one side to the other, as a spline of its own: which of the two counts at each of its points
    let (degree, sides): (usize, &[usize]) = if blend == Blend::Smooth { (3, &[0, 0, 1, 1]) } else { (1, &[0, 1]) };
    let knots = [vec![0.0; degree + 1], vec![1.0; degree + 1]].concat();
    let lines = |pair: &[Rows; 2]| {
        let net =
            (0..pair[0].net.len()).flat_map(|i| sides.iter().map(move |&side| (side, i))).map(|(s, i)| pair[s].net[i]);
        let rows =
            Rows { degree: pair[0].degree, knots: pair[0].knots.clone(), width: sides.len(), net: net.collect() };
        Mixed::along_u(rows, degree, knots.clone())
    };
    let corner = |u: usize, v: usize| {
        let net = &us[v].net;
        if u == 0 { net[0] } else { net[net.len() - 1] }
    };
    let net = sides.iter().flat_map(|&u| sides.iter().map(move |&v| (u, v))).map(|(u, v)| corner(u, v)).collect();
    let corners = Mixed { degree: [degree; 2], knots: [knots.clone(), knots.clone()], net };
    let (one, two) = (lines(&us), lines(&vs).swapped());
    let mut sum = match blend {
        // The nets of both have to be alike before their points are mixed
        Blend::Mean => Mixed::sum(vec![(one, 0.5), (two, 0.5)]),
        _ => Mixed::sum(vec![(one, 1.0), (two, 1.0), (corners, -1.0)]),
    };
    // The borders themselves, without the rounding of the sum
    let border = |pair: &[Rows; 2], degree: usize, knots: &[f64]| {
        pair.clone().map(|mut rows| {
            while rows.degree < degree {
                rows.raise();
            }
            rows.add_knots(knots);
            rows.net
        })
    };
    let count_v = sum.count_v();
    let last = sum.net.len() / count_v - 1;
    for (side, net) in border(&vs, sum.degree[1], &sum.knots[1]).into_iter().enumerate() {
        sum.net[side * last * count_v..][..count_v].copy_from_slice(&net);
    }
    for (side, net) in border(&us, sum.degree[0], &sum.knots[0]).into_iter().enumerate() {
        for (i, point) in net.into_iter().enumerate() {
            sum.net[i * count_v + side * (count_v - 1)] = point;
        }
    }
    sum.surface(weighted)
}

/// The same curve with the weight 1 at both ends, so that curves which meet have the same point there with its weight. For
/// ends of different weights it takes one degree more; the parameter stays.
fn ends_of_one(curve: &Spline) -> Result<Spline> {
    curve.check().map_err(refused)?;
    let (first, last) = curve.domain();
    let curve = curve.piece(first, last);
    if curve.weights.is_empty() {
        return Ok(curve);
    }
    let (a, b) = (curve.weights[0], curve.weights[curve.weights.len() - 1]);
    if a == b {
        return Ok(Spline { weights: curve.weights.iter().map(|w| w / a).collect(), ..curve });
    }
    let mut rows = curve.rows();
    rows.raise_by(&|t| 1.0 / a + (1.0 / b - 1.0 / a) * (t - first) / (last - first));
    let (points, weights) = crate::spline::net::part(&rows.net, true);
    Ok(Spline { degree: rows.degree, knots: rows.knots, points, weights })
}

/// What a curve covers when it moves along another one without turning: the point at (u, v) is `one(u) + two(v) - start`.
/// Both begin in the same point. This is the surface with two given borders that go off from one corner.
pub fn moved_along(one: &Segment, two: &Segment) -> Result<SplineSurface> {
    one.check().map_err(refused)?;
    two.check().map_err(refused)?;
    let start = one.start_point();
    let gap = (two.start_point() - start).length();
    if gap.is_nan() || gap > TOUCH {
        return Err(Error::refused(format!("the curves do not begin in one point: {gap:.6} mm")));
    }
    let (a, b) = (one.to_spline(), two.to_spline());
    let weight = |curve: &Spline, i: usize| if curve.weights.is_empty() { 1.0 } else { curve.weights[i] };
    let mut net = Vec::with_capacity(a.points.len() * b.points.len());
    for (i, &p) in a.points.iter().enumerate() {
        for (j, &q) in b.points.iter().enumerate() {
            // With weights: a/w + b/x - s = (a x + b w - s w x) / (w x)
            net.push(Weighted::new(p + (q - start), weight(&a, i) * weight(&b, j)));
        }
    }
    let weighted = !(a.weights.is_empty() && b.weights.is_empty());
    Mixed { degree: [a.degree, b.degree], knots: [a.knots, b.knots], net }.surface(weighted)
}

/// A curve as a segment over all of it.
pub fn whole(curve: Spline) -> Segment {
    let (start, end) = curve.domain();
    Segment { curve: Curve::Spline(Arc::new(curve)), start, end }
}
