// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves through points with directions, open and closed.

use super::equations::{Shares, exact};
use crate::Spline;
use crate::spline::basis::{shares, span};
use crate::spline::make::slopes;
use crate::spline::net::{Rows, Weighted, join};
use num::{Error, Result, Vec3};

/// The knots of a closed spline of degree 3 that go around a ring: three before the first parameter and three behind the
/// last one. `inner` are those of one round, `whole` its length, and `skipped` of them come before the last one at the
/// first parameter.
pub(super) fn ring(inner: &[f64], whole: f64, skipped: usize) -> Vec<f64> {
    let (m, back) = (inner.len() as isize, 3 - skipped as isize);
    let knot = |i: isize| inner[(i - back).rem_euclid(m) as usize] + whole * (i - back).div_euclid(m) as f64;
    (0..m + 7).map(knot).collect()
}

impl Spline {
    /// The curve of degree 3 through all points that runs in a given direction through some of them. `directions` has an
    /// entry for each point. A closed one goes back to the first point, which is not repeated.
    ///
    /// The parameter is the length of the straight ways between the points, and a point with a direction is passed at the
    /// speed 1. The curve bends evenly in every point without a direction, also in the first one of a closed curve; in
    /// one with a direction it has no corner, but its bend may jump. An open end without a direction follows the four
    /// points next to it, as in `Spline::through`.
    ///
    /// Without a direction it is the curve of `Spline::through` or `Spline::through_closed`. With one in the first point
    /// of a closed curve it is the one that OpenCascade's `GeomAPI_Interpolate` makes of directions with length 1.
    pub fn through_with(points: &[Vec3], closed: bool, directions: &[Option<Vec3>]) -> Result<Spline> {
        let fine = points.iter().chain(directions.iter().flatten()).all(|p| p.is_finite());
        if !fine {
            return Err(Error::refused("a point, a parameter or a direction is infinite or not a number"));
        }
        if directions.len() != points.len() {
            return Err(Error::refused("there is not one direction, or none, for each point"));
        }
        if directions.iter().all(Option::is_none) {
            let result = if closed { Spline::through_closed(points) } else { Spline::through(points, None, None) };
            return result.map_err(Error::refused);
        }
        if points.len() < if closed { 3 } else { 2 } {
            return Err(Error::refused("too few points for a curve"));
        }
        let mut places = vec![0.0];
        for i in 1..points.len() + usize::from(closed) {
            let way = (points[i % points.len()] - points[i - 1]).length();
            if !(way > 1e-9 && way.is_finite()) {
                return Err(Error::refused("two neighbouring points are the same"));
            }
            places.push(places[i - 1] + way);
        }
        let ways: Option<Vec<_>> =
            directions.iter().map(|way| way.map_or(Some(None), |way| way.unit().map(Some))).collect();
        Spline::through_at(points, &places, &ways.ok_or_else(|| Error::refused("a direction has no length"))?)
    }

    /// The same at given parameters, which rise. For a closed curve there is one more than there are points: where it comes
    /// back to the first one. A direction is here the derivative by the parameter, with its length.
    pub fn through_at(points: &[Vec3], places: &[f64], directions: &[Option<Vec3>]) -> Result<Spline> {
        let fine = points.iter().chain(directions.iter().flatten()).all(|p| p.is_finite())
            && places.iter().all(|t| t.is_finite());
        if !fine {
            return Err(Error::refused("a point, a parameter or a direction is infinite or not a number"));
        }
        let count = points.len();
        let closed = places.len() == count + 1;
        if places.len() < count || places.len() > count + 1 || directions.len() != count {
            return Err(Error::refused("the numbers of points, parameters and directions do not fit"));
        }
        if count < if closed { 3 } else { 2 } {
            return Err(Error::refused("too few points for a curve"));
        }
        if places.iter().any(|t| !t.is_finite()) || places.windows(2).any(|pair| pair[1] <= pair[0]) {
            return Err(Error::refused("the parameters of the points do not rise"));
        }
        // All numbers count from the first point, so that places far from the origin lose nothing
        let origin = points[0];
        let local: Vec<Vec3> = points.iter().map(|&p| p - origin).collect();
        let mut ways: Vec<Option<Vec3>> = directions.to_vec();
        for way in ways.iter().flatten() {
            if !(way.length() > 1e-12 && way.length().is_finite()) {
                return Err(Error::refused("a direction has no length"));
            }
        }
        if !closed {
            let net = join(&local, &[]);
            let near = count.min(4);
            let natural =
                |rows: std::ops::Range<usize>, at: usize| slopes(&net, 1, places, &rows.collect::<Vec<_>>(), at)[0].p;
            ways[0] = ways[0].or_else(|| Some(natural(0..near, 0)));
            ways[count - 1] = ways[count - 1].or_else(|| Some(natural(count - near..count, count - 1)));
        }
        // A point with a direction has its knot twice; the curve has as many points as there are knots
        let mut inner: Vec<f64> = Vec::new();
        for (i, &t) in places.iter().enumerate().take(count) {
            if closed || (i > 0 && i + 1 < count) {
                inner.extend(vec![t; if ways[i].is_some() { 2 } else { 1 }]);
            }
        }
        let (first, last) = (places[0], places[places.len() - 1]);
        let (knots, unknown) = if closed {
            (ring(&inner, last - first, usize::from(ways[0].is_some())), inner.len())
        } else {
            let mut knots = vec![first; 4];
            knots.append(&mut inner);
            knots.extend([last; 4]);
            let unknown = knots.len() - 4;
            (knots, unknown)
        };
        let mut equations: Vec<Shares> = Vec::new();
        let mut right = Vec::new();
        for i in 0..count {
            let s = span(&knots, 3, places[i]);
            let rows: [_; 2] = shares(&knots, 3, s, places[i]);
            let mut add = |order: usize, value: Vec3| {
                let row = (0..4).map(|j| ((s - 3 + j) % unknown, rows[order][j]));
                equations.push(row.filter(|share| share.1 != 0.0).collect());
                right.push(Weighted { p: value, w: 0.0 });
            };
            add(0, local[i]);
            if let Some(way) = ways[i] {
                add(1, way);
            }
        }
        let net = exact(unknown, &equations, &right);
        let mut net = net.ok_or_else(|| Error::refused("the points lie too unevenly for a curve through them"))?;
        if closed {
            net.extend_from_within(..3);
        }
        let whole = Rows { degree: 3, knots, width: 1, net }.piece(first, last);
        let mut around: Vec<Vec3> = whole.net.iter().map(|q| origin + q.p).collect();
        // The ends are the points themselves, without rounding
        let end = around.len() - 1;
        (around[0], around[end]) = (points[0], points[if closed { 0 } else { count - 1 }]);
        Ok(Spline { degree: 3, knots: whole.knots, points: around, weights: Vec::new() })
    }
}
