// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Newton's method: a place that lies on two surfaces, on a curve and a surface, or where two surfaces are as near to
//! each other as their surroundings allow.

use super::area::{Side, TOUCH};
use crate::Derivatives;
use num::Vec3;

/// A place on two surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub point: Vec3,
    pub a: (f64, f64),
    pub b: (f64, f64),
}

/// What settles a place on the crossing line of two surfaces.
#[derive(Clone, Copy, Debug)]
pub enum Third {
    /// It lies in a plane: a point of it and its normal.
    Plane(Vec3, Vec3),
    /// A parameter is given: of surface A (or B), u (or v), and its value.
    Parameter { of_a: bool, u: bool, value: f64 },
}

/// The steps along u and v that move a point of a surface by `way`, as well as its tangent plane allows.
pub fn steps(d: &Derivatives, way: Vec3) -> Option<(f64, f64)> {
    let (e, f, g) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v));
    let det = e * g - f * f;
    if det.is_nan() || det <= 1e-14 * e * g || e == 0.0 || g == 0.0 {
        return None;
    }
    let (along_u, along_v) = (way.dot(d.u), way.dot(d.v));
    Some(((along_u * g - along_v * f) / det, (along_v * e - along_u * f) / det))
}

/// The parts of two sides in which a search stays, as `Side::part` gives them.
pub type Parts = ([f64; 4], [f64; 4]);

/// The place of the crossing line that `third` settles, searched from `start`. `None` when the search does not end, or
/// ends farther than `far` from where it began.
pub fn place(sides: (&Side, &Side), parts: &Parts, start: &Place, third: Third, far: f64) -> Option<Place> {
    search(sides, parts, start, third, far, 40, true)
}

/// The same with a quick end, for places that have no pole of a surface around them.
pub fn place_quickly(sides: (&Side, &Side), parts: &Parts, start: &Place, third: Third, far: f64) -> Option<Place> {
    search(sides, parts, start, third, far, 12, false)
}

fn search(
    sides: (&Side, &Side),
    parts: &Parts,
    start: &Place,
    third: Third,
    far: f64,
    rounds: usize,
    poles: bool,
) -> Option<Place> {
    let (mut a, mut b) = (start.a, start.b);
    if let Third::Parameter { of_a, u, value } = third {
        let place = if of_a { &mut a } else { &mut b };
        *(if u { &mut place.0 } else { &mut place.1 }) = value;
    }
    let mut last = f64::INFINITY;
    for round in 0..rounds {
        let (da, db) = (sides.0.at(a, &parts.0), sides.1.at(b, &parts.1));
        let gap = db.point - da.point;
        let (na, nb) = (da.u.cross(da.v).unit()?, db.u.cross(db.v).unit()?);
        let (next_a, next_b, moved) = match third {
            Third::Plane(at, normal) => {
                // The common point of both tangent planes and the third one, seen from the point of A
                let line = na.cross(nb);
                let det = line.dot(normal);
                if det.abs() < 1e-13 {
                    return None;
                }
                let way = (normal.cross(na) * nb.dot(gap) + line * (at - da.point).dot(normal)) / det;
                (sides.0.step(a, &da, &parts.0, way, poles)?, sides.1.step(b, &db, &parts.1, way - gap, poles)?, way)
            }
            Third::Parameter { of_a, u, value } => {
                let (along, other, normal, gap) = if of_a { (&da, &db, nb, gap) } else { (&db, &da, na, -gap) };
                let line = if u { along.v } else { along.u };
                let slope = normal.dot(line);
                if slope.abs() < 1e-13 * line.length() {
                    return None;
                }
                let step = normal.dot(gap) / slope;
                let way = line * step;
                let own = |at: (f64, f64)| {
                    if u { (value, at.1 + step) } else { (at.0 + step, value) }
                };
                if of_a {
                    (own(a), sides.1.step(b, other, &parts.1, way - gap, poles)?, way)
                } else {
                    (sides.0.step(a, other, &parts.0, way - gap, poles)?, own(b), way)
                }
            }
        };
        (a, b) = (next_a, next_b);
        let size = moved.length().max(gap.length());
        if !size.is_finite() || moved.length() > 4.0 * far {
            return None;
        }
        // Only rounding is left when a step is tiny and no longer smaller than the one before
        let rounding = 1e-14 * (1.0 + da.point.length());
        if size <= rounding || (round > 2 && size <= 1e4 * rounding && size >= 0.5 * last) {
            let (pa, pb) = (sides.0.at(a, &parts.0).point, sides.1.at(b, &parts.1).point);
            let point = (pa + pb) * 0.5;
            let fine = (pa - pb).length() <= 1e-10 + 1e4 * rounding && (point - start.point).length() <= far;
            return if fine { Some(Place { point, a, b }) } else { None };
        }
        last = size;
    }
    None
}

/// The direction of the crossing line, n_A x n_B, with length 1, and the sine of the angle between the surfaces.
pub fn direction(sides: (&Side, &Side), parts: &Parts, place: &Place) -> Option<(Vec3, f64)> {
    let (da, db) = (sides.0.at(place.a, &parts.0), sides.1.at(place.b, &parts.1));
    let (na, nb) = (da.u.cross(da.v).unit()?, db.u.cross(db.v).unit()?);
    let line = na.cross(nb);
    Some((line.unit()?, line.length()))
}

/// A place where two surfaces come together and part again.
#[derive(Clone, Copy, Debug)]
pub struct Closest {
    pub place: Place,
    /// The distance between the surfaces.
    pub gap: f64,
    /// How fast it changes along the second way. Where that way is straight the search cannot get rid of it.
    pub slope: f64,
    /// How much faster A curves away from B: the largest value (by size) and the smallest, in 1/mm, with their
    /// directions.
    pub bends: [f64; 2],
    pub ways: [Vec3; 2],
}

/// Searches such a place from a point of A close by. `None` when it is farther than `far`, or cannot be told from here.
pub fn closest(sides: (&Side, &Side), start: &Place, far: f64) -> Option<Closest> {
    let (mut a, mut b) = (start.a, start.b);
    let first = sides.0.surface.derivatives(a.0, a.1).point;
    let mut last = f64::INFINITY;
    for round in 0..40 {
        let da = sides.0.surface.derivatives(a.0, a.1);
        b = sides.1.foot(da.point, b);
        let db = sides.1.surface.derivatives(b.0, b.1);
        let (na, nb) = (da.u.cross(da.v).unit()?, db.u.cross(db.v).unit()?);
        let e1 = da.u.unit()?;
        let e2 = na.cross(e1);
        // The distance from B as a function of the place on A, in steps of a millimetre along e1 and e2
        let slope = (e1.dot(nb), e2.dot(nb));
        let bend = |x: Vec3, y: Vec3| -> Option<f64> {
            let second = |d: &Derivatives, normal: Vec3, x: Vec3, y: Vec3| {
                let ((xu, xv), (yu, yv)) = (steps(d, x)?, steps(d, y)?);
                Some(d.uu.dot(normal) * xu * yu + d.uv.dot(normal) * (xu * yv + xv * yu) + d.vv.dot(normal) * xv * yv)
            };
            Some(second(&da, nb, x, y)? - second(&db, nb, x, y)?)
        };
        let (p, q, r) = (bend(e1, e1)?, bend(e1, e2)?, bend(e2, e2)?);
        // The main directions of [p q; q r]
        let turn = 0.5 * (2.0 * q).atan2(p - r);
        let (sin, cos) = turn.sin_cos();
        let mut main = [
            (p * cos * cos + 2.0 * q * sin * cos + r * sin * sin, cos, sin),
            (p * sin * sin - 2.0 * q * sin * cos + r * cos * cos, -sin, cos),
        ];
        if main[1].0.abs() > main[0].0.abs() {
            main.swap(0, 1);
        }
        let mut way = Vec3::ZERO;
        for (k, (bend, x, y)) in main.into_iter().enumerate() {
            // Along a line on which the surfaces stay together there is nothing to gain
            if bend.abs() > 1e-9 && (k == 0 || bend.abs() > 1e-4 * main[0].0.abs()) {
                way = way + (e1 * x + e2 * y) * (-(slope.0 * x + slope.1 * y) / bend);
            }
        }
        let (step_u, step_v) = steps(&da, way)?;
        let size = way.length();
        if !size.is_finite() || size > 4.0 * far || (da.point - first).length() > 2.0 * far {
            return None;
        }
        // Too far apart to come together where the way leads: a smaller cell looks again
        if (db.point - da.point).length() > 4.0 * (slope.0 * way.dot(e1) + slope.1 * way.dot(e2)).abs() + TOUCH {
            return None;
        }
        let rounding = 1e-14 * (1.0 + da.point.length());
        if size <= 1e2 * rounding || (round > 2 && size < 1e-8 && size >= 0.5 * last) {
            if (da.point - first).length() > far {
                return None;
            }
            let place = Place { point: (da.point + db.point) * 0.5, a, b };
            let ways = [e1 * main[0].1 + e2 * main[0].2, e1 * main[1].1 + e2 * main[1].2];
            let slope = (slope.0 * main[1].1 + slope.1 * main[1].2).abs();
            let gap = (db.point - da.point).length();
            return Some(Closest { place, gap, slope, bends: [main[0].0, main[1].0], ways });
        }
        last = size;
        a = sides.0.to_window((a.0 + step_u, a.1 + step_v));
    }
    None
}
