// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Spline surfaces at the same distance everywhere from another one.
//!
//! The parallel surface of a spline is no spline. What comes back goes through its places, and between them its distance
//! is measured: pieces are halved until it is small enough.

use super::basis::{shares, span, spans};
use super::make::solve;
use super::net::{Rows, Weighted, join, part};
use crate::{Derivatives, SplineSurface};
use num::{Error, Result, Vec3};

/// The degree of the new surface. The distance shrinks with the sixth power of the length of a piece, so it takes far
/// fewer pieces than the degree 3 would.
pub(super) const DEGREE: usize = 5;
/// Where the distance is measured in a piece, as shares of its length: between the places through which it goes.
pub(super) const LOOKS: [f64; 5] = [0.07, 0.3, 0.5, 0.7, 0.93];
/// So many pieces along one direction are no longer a surface to work with.
const MOST: usize = 1000;
/// How often the limit along the single directions is lowered, each time to a quarter.
const ROUNDS: usize = 5;
/// The least number of steps along u and v in which the curvature is looked at, before the place where it is largest is
/// searched.
const STEPS: usize = 32;
/// What has to be left of a radius of curvature, as a share of it. Nearer to the centre the pieces become so short that
/// the surface is a crease.
const LEAST: f64 = 0.01;
/// Derivatives shorter than this share of the longest ones say nothing about the curvature: that has their square under
/// the line, and the rounding above it.
const CLEAR: f64 = 1e-5;
/// Two directions with a larger sine than this between them make a crease.
const CREASE: f64 = 1e-6;

impl SplineSurface {
    /// The surface `distance` beside this one, on the side of its normal, and the largest distance from the true one
    /// that was measured. `u` and `v` are the parts that are needed; the new surface has them as its domain.
    pub(crate) fn beside(&self, distance: f64, [u, v]: [(f64, f64); 2], limit: f64) -> Result<(SplineSurface, f64)> {
        let holds = |(low, high): (f64, f64), (first, last): (f64, f64)| first <= low && low < high && high <= last;
        if !holds(u, self.domain_u()) || !holds(v, self.domain_v()) {
            return Err(Error::argument("a surface beside a spline surface needs a range inside its domain"));
        }
        let base = self.piece(u, v);
        base.is_smooth()?;
        base.has_room(distance)?;
        let mut inner = 0.5 * limit;
        for _ in 0..ROUNDS {
            let new = base.follow(distance, inner)?;
            let gap = base.gap(&new, distance)?;
            if gap <= limit {
                return Ok((new, gap));
            }
            inner *= 0.25;
        }
        Err(Error::refused(format!(
            "no spline surface was found that lies {distance} mm beside another one within {limit} mm"
        )))
    }

    /// The place `distance` beside the surface at u and v.
    fn place_beside(&self, distance: f64, u: f64, v: f64) -> Result<Vec3> {
        let (point, normal) = self.point_and_normal(u, v);
        let normal = normal.ok_or_else(|| {
            let Vec3 { x, y, z } = point;
            Error::refused(format!("a spline surface has no direction at ({x:.4}, {y:.4}, {z:.4}), as at a tip"))
        })?;
        Ok(point + normal * distance)
    }

    /// Refuses a surface with a crease: beside it lie two edges and a gap, or two surfaces that cross.
    fn is_smooth(&self) -> Result<()> {
        self.swapped().is_smooth_along_u()?;
        self.is_smooth_along_u()
    }

    fn is_smooth_along_u(&self) -> Result<()> {
        let steps = spans(&self.knots_u, self.degree_u);
        for pair in steps.windows(2) {
            let u = self.knots_u[pair[1]];
            if self.knots_u.iter().filter(|knot| **knot == u).count() < self.degree_u {
                continue;
            }
            for &span_v in &spans(&self.knots_v, self.degree_v) {
                for look in LOOKS {
                    let v = between(self.knots_v[span_v], self.knots_v[span_v + 1], look);
                    let [one, two] = [pair[0], pair[1]].map(|span_u| {
                        let d = self.derivatives_in(span_u, span_v, u, v);
                        (d.point, d.u.cross(d.v).unit())
                    });
                    let (Some(m), Some(n)) = (one.1, two.1) else { continue };
                    if m.cross(n).length() > CREASE || m.dot(n) < 0.0 {
                        let Vec3 { x, y, z } = one.0;
                        return Err(Error::missing(
                            &format!("a surface beside a spline surface with a crease near ({x:.4}, {y:.4}, {z:.4})"),
                            "geom",
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// Refuses a distance at which the parallel surface folds over itself: where the surface bends towards that side,
    /// it has to be shorter than the radius of curvature.
    fn has_room(&self, distance: f64) -> Result<()> {
        let (us, vs) = (looks(&self.knots_u, self.degree_u), looks(&self.knots_v, self.degree_v));
        let clear = [self.size(true) * CLEAR, self.size(false) * CLEAR];
        let left = |d: Derivatives| left_of_radius(&d, distance, clear);
        let mut least = (f64::INFINITY, 0, 0);
        for (i, &(span_u, u, _)) in us.iter().enumerate() {
            for (j, &(span_v, v, _)) in vs.iter().enumerate() {
                let found = left(self.derivatives_in(span_u, span_v, u, v));
                if found < least.0 {
                    least = (found, i, j);
                }
            }
        }
        if least.0.is_infinite() {
            return Ok(());
        }
        // From the worst place of the grid to the worst one in the piece around it
        let ((span_u, mut u, mut step_u), (span_v, mut v, mut step_v)) = (us[least.1], vs[least.2]);
        let (from_u, to_u) = (self.knots_u[span_u], self.knots_u[span_u + 1]);
        let (from_v, to_v) = (self.knots_v[span_v], self.knots_v[span_v + 1]);
        let mut worst = least.0;
        for _ in 0..200 {
            let mut better = None;
            for (a, b) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0)] {
                let there = ((u + a * step_u).clamp(from_u, to_u), (v + b * step_v).clamp(from_v, to_v));
                let found = left(self.derivatives_in(span_u, span_v, there.0, there.1));
                if found < worst {
                    worst = found;
                    better = Some(there);
                }
            }
            match better {
                Some(there) => (u, v) = there,
                None if step_u < 1e-6 * (to_u - from_u) => break,
                None => (step_u, step_v) = (0.5 * step_u, 0.5 * step_v),
            }
        }
        if worst >= LEAST {
            return Ok(());
        }
        let Vec3 { x, y, z } = self.derivatives_in(span_u, span_v, u, v).point;
        // worst = 1 - distance / radius
        let radius = distance.abs() / (1.0 - worst);
        Err(Error::refused(format!(
            "a spline surface that bends with the radius {radius:.4} mm near ({x:.4}, {y:.4}, {z:.4}) folds over itself \
             {} mm to that side",
            distance.abs()
        )))
    }

    /// A surface through places of the parallel one, whose lines along u and along v stay within `limit` of it.
    fn follow(&self, distance: f64, limit: f64) -> Result<SplineSurface> {
        let place = |u: f64, v: f64| self.place_beside(distance, u, v);
        let samples = |knots: &[f64], degree: usize| -> Vec<f64> {
            let each = |&i: &usize| [0.0, 0.5, 1.0].map(|share| between(knots[i], knots[i + 1], share));
            spans(knots, degree).iter().flat_map(each).collect()
        };
        let (us, vs) = (samples(&self.knots_u, self.degree_u), samples(&self.knots_v, self.degree_v));
        let knots_u = pieces(&self.knots_u, self.degree_u, limit, &|u| vs.iter().map(|&v| place(u, v)).collect())?;
        let knots_v = pieces(&self.knots_v, self.degree_v, limit, &|v| us.iter().map(|&u| place(u, v)).collect())?;
        let across = greville(&knots_v);
        let along_u = through(&knots_u, &|u| across.iter().map(|&v| place(u, v)).collect())?;
        let net = Rows::turned(&along_u.net, along_u.width);
        let along_v = Rows {
            degree: DEGREE,
            net: settle(&knots_v, net, along_u.count())?,
            width: along_u.count(),
            knots: knots_v,
        };
        let points = part(&Rows::turned(&along_v.net, along_v.width), false).0;
        Ok(SplineSurface {
            degree_u: DEGREE,
            degree_v: DEGREE,
            knots_u,
            knots_v: along_v.knots,
            points,
            weights: Vec::new(),
        })
    }

    /// The largest distance between a surface and the places beside this one at the same u and v, measured at 25 places
    /// of each piece. Infinite where the surface looks the other way, which it does behind a fold.
    fn gap(&self, new: &SplineSurface, distance: f64) -> Result<f64> {
        let places = |knots: &[f64]| -> Vec<f64> {
            let each = |&i: &usize| LOOKS.map(|look| between(knots[i], knots[i + 1], look));
            spans(knots, DEGREE).iter().flat_map(each).collect()
        };
        let vs = places(&new.knots_v);
        let mut largest = 0.0f64;
        for u in places(&new.knots_u) {
            for &v in &vs {
                let (point, normal) = self.point_and_normal(u, v);
                let (found, other) = new.point_and_normal(u, v);
                let (Some(normal), Some(other)) = (normal, other) else { return Ok(f64::INFINITY) };
                let away = (point + normal * distance - found).length();
                if !away.is_finite() || normal.dot(other) <= 0.0 {
                    return Ok(f64::INFINITY);
                }
                largest = largest.max(away);
            }
        }
        Ok(largest)
    }
}

pub(super) fn between(from: f64, to: f64, share: f64) -> f64 {
    if share == 1.0 { to } else { from + (to - from) * share }
}

/// Places in all steps of a spline, with their ends from both sides: the knot of the step, the place, and the way to the
/// next one.
fn looks(knots: &[f64], degree: usize) -> Vec<(usize, f64, f64)> {
    let all = spans(knots, degree);
    let steps = STEPS.div_ceil(all.len()).max(4);
    let each = |&i: &usize| {
        let (from, to) = (knots[i], knots[i + 1]);
        (0..=steps).map(move |k| (i, between(from, to, k as f64 / steps as f64), (to - from) / steps as f64))
    };
    all.iter().flat_map(each).collect()
}

/// The smaller radius of curvature that is left at a place `distance` beside the surface, as a share of what it was;
/// above 1 where it grows. Infinite at a pole and next to it, where the derivatives are shorter than `clear`: the places
/// beside it tell more.
fn left_of_radius(d: &Derivatives, distance: f64, clear: [f64; 2]) -> f64 {
    let across = d.u.cross(d.v);
    let (e, f, g) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v));
    let square = e * g - f * f;
    let is_clear = d.u.length() > clear[0] && d.v.length() > clear[1] && square > 1e-12 * e * g;
    let Some(normal) = across.unit().filter(|_| is_clear) else { return f64::INFINITY };
    let (l, m, n) = (d.uu.dot(normal), d.uv.dot(normal), d.vv.dot(normal));
    let mean = (e * n - 2.0 * f * m + g * l) / (2.0 * square);
    let product = (l * n - m * m) / square;
    let apart = (mean * mean - product).max(0.0).sqrt();
    1.0 - (distance * (mean + apart)).max(distance * (mean - apart))
}

/// The places where the points of a spline of `DEGREE` count most: through values there it always finds its way.
fn greville(knots: &[f64]) -> Vec<f64> {
    let count = knots.len() - DEGREE - 1;
    (0..count)
        .map(|i| {
            let around = &knots[i + 1..=i + DEGREE];
            // Without rounding where all of them are one knot
            if around[0] == around[DEGREE - 1] { around[0] } else { around.iter().sum::<f64>() / DEGREE as f64 }
        })
        .collect()
}

pub(super) type Places<'a> = &'a dyn Fn(f64) -> Result<Vec<Vec3>>;

/// The spline of `DEGREE` with these knots through the rows that a function gives.
pub(super) fn through(knots: &[f64], row: Places) -> Result<Rows> {
    let mut net = Vec::new();
    let mut width = 0;
    for t in greville(knots) {
        let points = row(t)?;
        width = points.len();
        net.extend(join(&points, &[]));
    }
    Ok(Rows { degree: DEGREE, knots: knots.to_vec(), net: settle(knots, net, width)?, width })
}

/// The points of a spline from its rows at the places of `greville`.
fn settle(knots: &[f64], rows: Vec<Weighted>, width: usize) -> Result<Vec<Weighted>> {
    let places = greville(knots);
    let line = |&t: &f64| {
        let s = span(knots, DEGREE, t);
        let mut line = vec![0.0; places.len()];
        line[s - DEGREE..=s].copy_from_slice(&shares::<1>(knots, DEGREE, s, t)[0][..=DEGREE]);
        line
    };
    solve(places.iter().map(line).collect(), rows, width).map_err(Error::broken)
}

/// Knots for a spline of `DEGREE` that stays within `limit` of the rows that a function gives, at first those of the
/// surface beside which it lies.
///
/// The parallel surface has one derivative less than the surface, because its places need the normal. So each knot is
/// there once more often than the degree alone would ask for, and a knot in the middle of a piece once.
fn pieces(old: &[f64], degree: usize, limit: f64, row: Places) -> Result<Vec<f64>> {
    let (first, last) = (old[0], old[old.len() - 1]);
    let mut knots = vec![first; DEGREE + 1];
    let mut i = degree + 1;
    while old[i] < last {
        let times = old[i..].iter().take_while(|knot| **knot == old[i]).count();
        let wanted = (DEGREE + 1 + times).saturating_sub(degree).clamp(1, DEGREE);
        knots.extend(std::iter::repeat_n(old[i], wanted));
        i += times;
    }
    knots.extend([last; DEGREE + 1]);
    loop {
        let rows = through(&knots, row)?;
        let mut middles = Vec::new();
        for i in rows.spans() {
            let (from, to) = (knots[i], knots[i + 1]);
            for look in LOOKS {
                let t = between(from, to, look);
                let found = &rows.at(t)[0];
                // Written so that a number that is not finite counts as too far away
                if !row(t)?.iter().zip(found).all(|(wanted, found)| (*wanted - found.p).length() <= limit) {
                    middles.push(between(from, to, 0.5));
                    break;
                }
            }
        }
        if middles.is_empty() {
            return Ok(knots);
        }
        if rows.spans().len() + middles.len() > MOST {
            return Err(Error::refused(format!(
                "a spline surface bends so sharply that {MOST} pieces do not follow it within {limit} mm"
            )));
        }
        knots.extend(middles);
        knots.sort_unstable_by(f64::total_cmp);
    }
}
