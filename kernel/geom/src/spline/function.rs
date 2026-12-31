// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A spline surface that follows a function of its two parameters.

use super::basis::spans;
use super::beside::{DEGREE, LOOKS, MOST, between, greville, pieces, settle, through};
use super::net::{Rows, part};
use crate::SplineSurface;
use num::{Error, Result, Vec3};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

/// With more pieces than this in all, a surface is no longer one to work with.
const PIECES: usize = 40_000;
/// At least so many places across a direction are looked at while its knots are searched.
const ACROSS: usize = 9;

/// One direction of the function: where it is defined, and how smooth it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stops<'a> {
    /// Knots of a spline of `degree`, the first and the last of them `degree + 1` times. At an inner knot the function
    /// may be as rough as that spline.
    pub knots: &'a [f64],
    /// See `knots`.
    pub degree: usize,
}

impl Stops<'_> {
    fn check(&self) -> Result<()> {
        let count = self.degree + 1;
        let sound = self.knots.len() >= 2 * count
            && self.degree >= 1
            && self.knots.iter().all(|knot| knot.is_finite())
            && self.knots.windows(2).all(|pair| pair[0] <= pair[1])
            && self.knots[0] == self.knots[count - 1]
            && self.knots[self.knots.len() - count] == self.knots[self.knots.len() - 1]
            && self.knots[0] < self.knots[self.knots.len() - 1];
        if sound { Ok(()) } else { Err(Error::argument("a surface along a function needs knots that rise")) }
    }

    /// Places in all steps, with their ends.
    fn places(&self) -> Vec<f64> {
        let spans = spans(self.knots, self.degree);
        let steps = ACROSS.div_ceil(spans.len()).max(2);
        let each =
            |&i: &usize| (0..=steps).map(move |k| between(self.knots[i], self.knots[i + 1], k as f64 / steps as f64));
        spans.iter().flat_map(each).collect()
    }
}

impl SplineSurface {
    /// The surface of degree 5 in both directions whose places lie within `limit` millimetres of those that a function
    /// gives for the same u and v, and the largest distance that was measured, at 25 places of each piece. It goes
    /// through the function's places at its corners, so where these close, the surface does.
    ///
    /// Refused when 1000 pieces along one direction, or 40 000 in all, do not suffice, as beside a kink that is not among
    /// the stops.
    pub fn along_function(
        u: Stops,
        v: Stops,
        limit: f64,
        place: &dyn Fn(f64, f64) -> Result<Vec3>,
    ) -> Result<(SplineSurface, f64)> {
        u.check()?;
        v.check()?;
        if !(limit >= 1e-9 && limit.is_finite()) {
            return Err(Error::argument("a surface along a function needs a limit of at least 1e-9 mm"));
        }
        // The search comes back to many places, and a function may be slow
        let known = RefCell::new(HashMap::new());
        let place = &|u: f64, v: f64| -> Result<Vec3> {
            let key = [u, v].map(f64::to_bits);
            if let Some(there) = known.borrow().get(&key) {
                return Ok(*there);
            }
            let there = place(u, v)?;
            known.borrow_mut().insert(key, there);
            Ok(there)
        };
        let (us, vs) = (u.places(), v.places());
        let inner = 0.5 * limit;
        let row = |t: f64| vs.iter().map(|&v| place(t, v)).collect();
        let mut knots_u = pieces(u.knots, u.degree, 0, inner, &row)?;
        let row = |t: f64| us.iter().map(|&u| place(u, t)).collect();
        let mut knots_v = pieces(v.knots, v.degree, 0, inner, &row)?;
        loop {
            let new = laid(knots_u, knots_v, place)?;
            let Apart { gap, wide_u, wide_v } = apart(&new, place, limit)?;
            if gap <= limit {
                return Ok((new, gap));
            }
            // What bends along a slanted line is seen by neither direction alone: the pieces that miss it are halved
            (knots_u, knots_v) = (new.knots_u, new.knots_v);
            for (knots, wide) in [(&mut knots_u, wide_u), (&mut knots_v, wide_v)] {
                let middles: Vec<f64> = wide.iter().map(|&i| between(knots[i], knots[i + 1], 0.5)).collect();
                knots.extend(middles);
                knots.sort_unstable_by(f64::total_cmp);
                if spans(knots, DEGREE).len() > MOST {
                    return Err(Error::refused(format!(
                        "no spline surface with at most {MOST} pieces in a row follows a function within {limit} mm"
                    )));
                }
            }
            if spans(&knots_u, DEGREE).len() * spans(&knots_v, DEGREE).len() > PIECES {
                return Err(Error::refused(format!(
                    "a function bends so sharply along a slanted line that {PIECES} pieces do not follow it within {limit} mm"
                )));
            }
        }
    }
}

/// The surface with these knots through the places of a function.
pub(super) fn laid(
    knots_u: Vec<f64>,
    knots_v: Vec<f64>,
    place: &dyn Fn(f64, f64) -> Result<Vec3>,
) -> Result<SplineSurface> {
    let across = greville(&knots_v);
    let along_u = through(&knots_u, &|u| across.iter().map(|&v| place(u, v)).collect())?;
    let net = Rows::turned(&along_u.net, along_u.width);
    let count = along_u.count();
    let along_v = Rows { degree: DEGREE, net: settle(&knots_v, net, count)?, width: count, knots: knots_v };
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

/// How far a surface lies beside the places of a function.
struct Apart {
    gap: f64,
    /// The pieces along u, by the knot at which they begin, in which it is further than it may be, and those along v.
    wide_u: BTreeSet<usize>,
    wide_v: BTreeSet<usize>,
}

/// Compares a surface with the places of a function at the same u and v.
fn apart(surface: &SplineSurface, place: &dyn Fn(f64, f64) -> Result<Vec3>, limit: f64) -> Result<Apart> {
    let places = |knots: &[f64]| -> Vec<(usize, f64)> {
        let each = |&i: &usize| LOOKS.map(|look| (i, between(knots[i], knots[i + 1], look)));
        spans(knots, DEGREE).iter().flat_map(each).collect()
    };
    let vs = places(&surface.knots_v);
    let mut found = Apart { gap: 0.0, wide_u: BTreeSet::new(), wide_v: BTreeSet::new() };
    for (i, u) in places(&surface.knots_u) {
        for &(j, v) in &vs {
            let away = (place(u, v)? - surface.point(u, v)).length();
            if !away.is_finite() {
                return Err(Error::refused("a function that has no place somewhere"));
            }
            found.gap = found.gap.max(away);
            if away > limit {
                found.wide_u.insert(i);
                found.wide_v.insert(j);
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn knots(from: f64, to: f64) -> Vec<f64> {
        [[from; 6], [to; 6]].concat()
    }

    #[test]
    fn a_ring_is_followed_and_closes() {
        let (u, v) = (knots(0.0, TAU), knots(0.0, TAU));
        let ring = |u: f64, v: f64| {
            let ((a, b), (c, d)) = ((u % TAU).sin_cos(), (v % TAU).sin_cos());
            Ok(Vec3::new((20.0 + 5.0 * d) * b, (20.0 + 5.0 * d) * a, 5.0 * c))
        };
        let stops = |knots| Stops { knots, degree: 5 };
        let (surface, gap) = SplineSurface::along_function(stops(&u), stops(&v), 1e-5, &ring).unwrap();
        assert!(gap <= 1e-5 && surface.is_closed_u() && surface.is_closed_v());
        // At places that the fit did not look at, against the equation of the ring
        for i in 0..97 {
            let p = surface.point(TAU * i as f64 / 97.0, TAU * (i * 31 % 97) as f64 / 97.0);
            let off = (p.x.hypot(p.y) - 20.0).hypot(p.z) - 5.0;
            assert!(off.abs() <= 1.5e-5, "{off}");
        }
        assert!(surface.knots_u.len() < 60, "{} knots", surface.knots_u.len());
    }

    #[test]
    fn a_kink_needs_its_stop() {
        let v = knots(0.0, 1.0);
        let roof = |u: f64, v: f64| Ok(Vec3::new(u, v, (u - 0.3).abs()));
        let with = [0.0, 0.0, 0.3, 1.0, 1.0];
        let v = Stops { knots: &v, degree: 5 };
        let (surface, gap) = SplineSurface::along_function(Stops { knots: &with, degree: 1 }, v, 1e-7, &roof).unwrap();
        assert!(gap < 1e-12 && surface.count_u() == 11);
        let without = Stops { knots: &[0.0, 0.0, 1.0, 1.0], degree: 1 };
        assert!(SplineSurface::along_function(without, v, 1e-12, &|u, v| roof(u + 0.01, v)).is_err());
        assert!(SplineSurface::along_function(without, v, f64::NAN, &roof).is_err());
    }

    /// A narrow ridge that runs across both directions: only the pieces that miss it are divided, and a place that was
    /// asked for once is not asked for again.
    #[test]
    fn a_slanted_ridge_needs_few_pieces() {
        let (u, v) = (knots(0.0, 1.0), knots(0.0, 1.0));
        let asked = std::cell::RefCell::new(std::collections::HashSet::new());
        let ridge = |u: f64, v: f64| {
            assert!(asked.borrow_mut().insert([u, v].map(f64::to_bits)), "asked for twice: {u}, {v}");
            let off = 20.0 * (u - v - 0.03);
            Ok(Vec3::new(u, v, 1.0 / (1.0 + off * off)))
        };
        let stops = |knots| Stops { knots, degree: 5 };
        let (new, gap) = SplineSurface::along_function(stops(&u), stops(&v), 1e-5, &ridge).unwrap();
        assert!(gap <= 1e-5);
        // Degree 5 follows a ridge of half the width 0.05 within 1e-5 with steps of about 1 / 80, and halving reaches these
        // with 128 pieces, which have 133 points
        assert!(new.points.len() <= 133 * 133, "{} points", new.points.len());
    }
}
