// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces at a distance from others.

use super::curves::extended;
use super::parts::Part;
use geom::{Frame, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// A free surface at a distance may lie this far beside the true one, in millimetres.
const FREE: f64 = 2e-5;
/// The most places along each direction from which such a surface is made.
const MOST: usize = 260;

/// The surface of a face, `by` further out of the body.
pub(crate) fn beside(number: usize, face: &Part, near: Vec3, by: f64) -> Result<Surface> {
    let along = if face.flipped { -by } else { by };
    let gone = |what: &str| Error::refused(format!("face {number}: {what} would have no radius left"));
    Ok(match &face.surface {
        Surface::Plane { frame } => {
            Surface::Plane { frame: Frame { origin: frame.origin + frame.z * along, ..*frame } }
        }
        Surface::Cylinder { frame, radius } => {
            if radius + along <= 1e-6 {
                return Err(gone("the cylinder"));
            }
            Surface::Cylinder { frame: *frame, radius: radius + along }
        }
        Surface::Cone { frame, radius, half_angle } => {
            // Behind the tip the normal points towards the axis of the other side
            let foot = face.surface.nearest(near);
            let behind = radius + foot.v * half_angle.tan() < 0.0;
            let along = if behind { -along } else { along };
            Surface::Cone { frame: *frame, radius: radius + along / half_angle.cos(), half_angle: *half_angle }
        }
        Surface::Sphere { frame, radius } => {
            if radius + along <= 1e-6 {
                return Err(gone("the ball"));
            }
            Surface::Sphere { frame: *frame, radius: radius + along }
        }
        Surface::Torus { frame, major, minor } => {
            if minor + along <= 1e-6 {
                return Err(gone("the tube"));
            }
            Surface::Torus { frame: *frame, major: *major, minor: minor + along }
        }
        Surface::Spline(spline) => Surface::Spline(Arc::new(free(number, spline, along)?)),
    })
}

/// A spline surface at a distance along its normal, through ever more places until it is close enough. It is made from the
/// surface that goes on behind its ends, because the neighbours are met outside of them.
fn free(number: usize, spline: &Arc<SplineSurface>, along: f64) -> Result<SplineSurface> {
    let Surface::Spline(long) = extended(&Surface::Spline(spline.clone())) else {
        return Err(Error::broken("an extended spline surface"));
    };
    let place = |u: f64, v: f64| -> Result<Vec3> {
        let (p, normal) = long.point_and_normal(u, v);
        let normal = normal.ok_or_else(|| {
            Error::refused(format!("face {number}: the surface has no normal near {}", super::parts::place(p)))
        })?;
        Ok(p + normal * along)
    };
    bends(number, spline, along)?;
    if is_rough(&spline.knots_u, spline.domain_u(), spline.degree_u)
        || is_rough(&spline.knots_v, spline.domain_v(), spline.degree_v)
    {
        let range = [long.domain_u(), long.domain_v()];
        let made = Surface::Spline(long).parallel(along, range, FREE);
        let made = made.map_err(|error| Error { text: format!("face {number}: {}", error.text), ..error })?;
        let Surface::Spline(made) = made.surface else {
            return Err(Error::broken("a free surface at a distance that is not free"));
        };
        return Ok(Arc::unwrap_or_clone(made));
    }
    let mut parts = [stations(&long.knots_u, long.domain_u(), 3), stations(&long.knots_v, long.domain_v(), 3)];
    let closed = [long.is_closed_u(), long.is_closed_v()];
    if closed.contains(&true) {
        return Err(Error::missing("another distance for a free face that closes on itself", "feature"));
    }
    loop {
        let mut lines = Vec::with_capacity(parts[0].len());
        for u in &parts[0] {
            let points = parts[1].iter().map(|v| place(*u, *v)).collect::<Result<Vec<Vec3>>>()?;
            lines.push(points);
        }
        let made = through(&lines, &parts).ok_or_else(|| {
            Error::refused(format!("face {number}: no free surface leads through its places at the new distance"))
        })?;
        // Between the places it is farthest from the true surface
        let mut worst = [0.0f64; 2];
        for (i, one) in parts[0].windows(2).enumerate() {
            for (j, two) in parts[1].windows(2).enumerate() {
                let (u, v) = ((one[0] + one[1]) * 0.5, (two[0] + two[1]) * 0.5);
                if (i + j) % 3 == 0 {
                    worst[0] = worst[0].max((made.point(u, two[0]) - place(u, two[0])?).length());
                    worst[1] = worst[1].max((made.point(one[0], v) - place(one[0], v)?).length());
                }
            }
        }
        if worst.iter().all(|gap| *gap <= FREE) {
            return Ok(made);
        }
        for (gap, own) in worst.iter().zip(&mut parts) {
            if *gap > FREE {
                if own.len() > MOST {
                    return Err(Error::refused(format!(
                        "face {number}: its free surface at the new distance bends too much to be followed"
                    )));
                }
                let halves = own.windows(2).flat_map(|pair| [pair[0], (pair[0] + pair[1]) * 0.5]);
                *own = halves.chain(own.last().copied()).collect();
            }
        }
    }
}

/// Whether the pieces of a spline can meet in a knot where the third derivative jumps. The curvature then has a kink, and
/// the surface at a distance is only once smooth there: one of degree 3 through its places comes no closer.
fn is_rough(knots: &[f64], (first, last): (f64, f64), degree: usize) -> bool {
    let inner = |knot: &&f64| **knot > first && **knot < last;
    knots.iter().filter(inner).any(|knot| knots.iter().filter(|other| *other == knot).count() + 3 > degree)
}

/// Refuses a distance at which the surface would fold over: where it is hollow more sharply than that.
fn bends(number: usize, spline: &SplineSurface, along: f64) -> Result<()> {
    let own = Surface::Spline(Arc::new(spline.clone()));
    let (us, vs) = (stations(&spline.knots_u, spline.domain_u(), 6), stations(&spline.knots_v, spline.domain_v(), 6));
    for u in &us {
        for v in &vs {
            let d = own.derivatives(*u, *v);
            let Some(n) = d.u.cross(d.v).unit() else { continue };
            let (e, f, g) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v));
            let (l, m, k) = (d.uu.dot(n), d.uv.dot(n), d.vv.dot(n));
            let first = e * g - f * f;
            let (mean, whole) = ((e * k - 2.0 * f * m + g * l) / (2.0 * first), (l * k - m * m) / first);
            // Both factors by which lengths change; the first one starts at 1
            let root = (mean * mean - whole).max(0.0).sqrt();
            if (1.0 - along * (mean + root)).min(1.0 - along * (mean - root)) <= 1e-3 {
                let at = super::parts::place(d.point);
                return Err(Error::refused(format!("face {number}: it bends more sharply than {along:.3} near {at}")));
            }
        }
    }
    Ok(())
}

/// The knots with `inside` steps between each two.
fn stations(knots: &[f64], (first, last): (f64, f64), inside: usize) -> Vec<f64> {
    let mut stops: Vec<f64> = knots.iter().copied().filter(|t| *t >= first && *t <= last).collect();
    stops.dedup_by(|b, a| *b - *a <= 1e-9 * (last - first));
    let steps = stops.windows(2);
    let mut result: Vec<f64> =
        steps.flat_map(|pair| (0..inside).map(|i| pair[0] + (pair[1] - pair[0]) * i as f64 / inside as f64)).collect();
    result.push(last);
    result
}

/// The surface of degree 3 along both directions through a grid of places at these parameters.
fn through(lines: &[Vec<Vec3>], parts: &[Vec<f64>; 2]) -> Option<SplineSurface> {
    let rows: Option<Vec<Spline>> = lines.iter().map(|line| curve(line, &parts[1])).collect();
    let rows = rows?;
    let knots_v = rows.first()?.knots.clone();
    let count = rows.first()?.points.len();
    let mut columns = Vec::with_capacity(count);
    for j in 0..count {
        let line: Vec<Vec3> = rows.iter().map(|row| row.points[j]).collect();
        columns.push(curve(&line, &parts[0])?);
    }
    let knots_u = columns.first()?.knots.clone();
    let points = (0..columns[0].points.len()).flat_map(|i| columns.iter().map(move |column| column.points[i]));
    let points = points.collect();
    Some(SplineSurface { degree_u: 3, degree_v: 3, knots_u, knots_v, points, weights: Vec::new() })
}

/// The curve of degree 3 through places at given parameters. Its third derivative does not jump at the second place and
/// the one before the last ("not a knot": de Boor, A Practical Guide to Splines, chapter IV).
fn curve(places: &[Vec3], at: &[f64]) -> Option<Spline> {
    let n = places.len();
    if n < 4 {
        return None;
    }
    let mut knots = vec![at[0]; 4];
    knots.extend(&at[2..n - 2]);
    knots.extend([at[n - 1]; 4]);
    // The basis functions at each place; only four are not 0
    let mut rows: Vec<(usize, [f64; 4])> = Vec::with_capacity(n);
    for t in at {
        let span = (3..n).rev().find(|i| knots[*i] <= *t && knots[*i] < knots[*i + 1])?;
        let mut basis = [1.0, 0.0, 0.0, 0.0];
        for k in 1..4 {
            let mut saved = 0.0;
            for r in 0..k {
                let (right, left) = (knots[span + r + 1] - t, t - knots[span + 1 + r - k]);
                let share = basis[r] / (right + left);
                basis[r] = saved + right * share;
                saved = left * share;
            }
            basis[k] = saved;
        }
        rows.push((span - 3, basis));
    }
    // A band matrix: elimination without exchanging rows is stable for it (de Boor, chapter XIII)
    let mut points: Vec<Vec3> = places.to_vec();
    let mut band: Vec<[f64; 9]> = vec![[0.0; 9]; n];
    for (i, (first, basis)) in rows.iter().enumerate() {
        for (k, value) in basis.iter().enumerate() {
            let column = first + k + 4;
            if *value != 0.0 {
                band[i][column.checked_sub(i)?] = *value;
            }
        }
    }
    for i in 0..n {
        let pivot = band[i][4];
        if pivot.abs() < 1e-14 {
            return None;
        }
        for below in i + 1..(i + 5).min(n) {
            let factor = band[below][4 + i - below] / pivot;
            if factor != 0.0 {
                for column in i..(i + 5).min(n) {
                    band[below][4 + column - below] -= factor * band[i][4 + column - i];
                }
                points[below] = points[below] - points[i] * factor;
            }
        }
    }
    for i in (0..n).rev() {
        let known = (i + 1..(i + 5).min(n)).fold(Vec3::ZERO, |sum, k| sum + points[k] * band[i][4 + k - i]);
        points[i] = (points[i] - known) / band[i][4];
    }
    Some(Spline { degree: 3, knots, points, weights: Vec::new() })
}
