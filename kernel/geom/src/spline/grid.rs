// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces through the points of a grid, and near the places that a function gives.

use super::make::{slopes, through, through_around};
use super::net::{Rows, Weighted, join, part};
use crate::SplineSurface;
use num::Vec3;

/// So many points next to an end say how a row leaves it, together with the point at the far end.
const NEIGHBOURS: usize = 8;

/// How a row of points begins and ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    /// Open. At each end the row has the slope of the one polynomial through the eight points next to it and the point
    /// at the far end; with up to nine points, of the polynomial through all of them.
    Open,
    /// Closed: behind the last point comes the first one again. There the slope is the mean of the two that an open row
    /// would have, so the tangent goes through and the curvature may jump.
    Seam,
    /// Closed, and as smooth at the first point as at all others.
    Ring,
}

/// One direction of a grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// The parameter of every point, rising. A closed way has one more at its end: where the first point comes again.
    pub places: Vec<f64>,
    /// What happens at the ends.
    pub ends: Ends,
}

impl Way {
    /// Parameters at equal steps from `from` to `to` for a row of `count` points, at most a million.
    pub fn even(count: usize, from: f64, to: f64, ends: Ends) -> Way {
        let count = count.min(1_000_000);
        let steps = if ends == Ends::Open { count.saturating_sub(1) } else { count };
        let step = (to - from) / steps.max(1) as f64;
        let place = |i: usize| if i > 0 && i == steps { to } else { from + step * i as f64 };
        Way { places: (0..=steps).map(place).collect(), ends }
    }

    /// How many points a row has.
    fn count(&self) -> Result<usize, &'static str> {
        let (count, least) = match self.ends {
            Ends::Open => (self.places.len(), 2),
            Ends::Seam | Ends::Ring => (self.places.len().saturating_sub(1), 3),
        };
        if count < least {
            return Err("a grid needs two points in a row, and three in a closed one");
        }
        if !self.places.iter().all(|t| t.is_finite()) || self.places.windows(2).any(|step| step[1] <= step[0]) {
            return Err("the parameters of the points do not rise");
        }
        Ok(count)
    }

    /// Splines through the columns of `net`, which has `width` of them.
    fn through(&self, mut net: Vec<Weighted>, width: usize) -> Result<Rows, &'static str> {
        if self.ends == Ends::Ring {
            return through_around(&net, width, &self.places);
        }
        let count = self.places.len();
        if self.ends == Ends::Seam {
            net.extend_from_within(..width);
        } else if count <= 3 {
            return through(&net, width, &self.places, None, None);
        }
        let near = count.min(NEIGHBOURS);
        let mut first: Vec<usize> = (0..near).collect();
        let mut last: Vec<usize> = (count - near..count).collect();
        if count > near {
            first.push(count - 1);
            last.push(0);
        }
        let mut start = slopes(&net, width, &self.places, &first, 0);
        let mut end = slopes(&net, width, &self.places, &last, count - 1);
        if self.ends == Ends::Seam {
            let middle = |(a, b): (&Weighted, &Weighted)| a.towards(*b, 0.5);
            start = start.iter().zip(&end).map(middle).collect();
            end = start.clone();
        }
        through(&net, width, &self.places, Some(start), Some(end))
    }
}

impl SplineSurface {
    /// The surface of degree 3 through all points of a grid, with knots at the parameters of the points. The point with
    /// number i along u and j along v is `points[i * n + j]`, where n is how many a row along v has. There is no
    /// tolerance: the surface goes through the points. An open row of two or three points gets the degree 1 or 2.
    ///
    /// With even parameters from 0 to 1 this is what OpenCascade 7.8 calls `GeomAPI_PointsToBSplineSurface::Interpolate`
    /// with `Approx_IsoParametric`, open (`Ends::Open`) or periodic (`Ends::Seam`), from five points in a row on.
    /// OpenCascade loses the digits of its slopes at the ends in rows of about a hundred points and more, so its
    /// surfaces have a small wave there, and these have none.
    pub fn through_grid(points: &[Vec3], u: &Way, v: &Way) -> Result<SplineSurface, &'static str> {
        let (count_u, count_v) = (u.count()?, v.count()?);
        if count_u.checked_mul(count_v) != Some(points.len()) {
            return Err("the number of points does not fit the grid");
        }
        if !points.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            return Err("a point is infinite or not a number");
        }
        let along_v = v.through(Rows::turned(&join(points, &[]), count_v), count_u)?;
        let along_u = u.through(Rows::turned(&along_v.net, count_u), along_v.count())?;
        Ok(SplineSurface {
            degree_u: along_u.degree,
            degree_v: along_v.degree,
            knots_u: along_u.knots,
            knots_v: along_v.knots,
            points: part(&along_u.net, false).0,
            weights: Vec::new(),
        })
    }

    /// The surface of degree 3 whose control points are the places that a function gives, each at the parameters where
    /// that control point counts most (Schoenberg's spline, with the places of Greville). `spans` says into how many
    /// equal parts u and v are divided. It runs near the function and not through its places, but it never leaves the
    /// range of their values: a height that stays between 1 and 3 does so here too. Where the function is straight over
    /// the three parts to each side, the surface is equal to it.
    pub fn near_function(
        u: (f64, f64),
        v: (f64, f64),
        spans: [usize; 2],
        place: impl Fn(f64, f64) -> Vec3,
    ) -> Result<SplineSurface, &'static str> {
        let rises = |(from, to): (f64, f64)| (to - from).is_finite() && from < to;
        if spans.contains(&0) || !rises(u) || !rises(v) {
            return Err("a surface needs a part and a rising range in both directions");
        }
        if spans[0].max(spans[1]) > 10_000 || spans[0] * spans[1] > 1_000_000 {
            return Err("more than a million parts of a surface");
        }
        let (knots_u, knots_v) = (even_knots(u, spans[0]), even_knots(v, spans[1]));
        let middles = |knots: &[f64]| -> Vec<f64> {
            (1..knots.len() - 3).map(|i| (knots[i] + knots[i + 1] + knots[i + 2]) / 3.0).collect()
        };
        let across = middles(&knots_v);
        let points: Vec<Vec3> = middles(&knots_u)
            .iter()
            .flat_map(|&u| across.iter().map(move |&v| (u, v)))
            .map(|(u, v)| place(u, v))
            .collect();
        if !points.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            return Err("a place of the function is infinite or not a number");
        }
        Ok(SplineSurface { degree_u: 3, degree_v: 3, knots_u, knots_v, points, weights: Vec::new() })
    }
}

/// The knots of degree 3 at equal steps, four times at both ends.
fn even_knots((from, to): (f64, f64), spans: usize) -> Vec<f64> {
    let step = (to - from) / spans as f64;
    let mut knots = vec![from; 4];
    knots.extend((1..spans).map(|i| from + step * i as f64));
    knots.extend([to; 4]);
    knots
}
