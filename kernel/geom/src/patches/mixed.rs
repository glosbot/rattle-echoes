// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Nets of points in two directions that can be added: what surfaces are put together from.

use crate::SplineSurface;
use crate::spline::net::{Rows, Weighted, join, part};
use num::{Error, Result};

/// Knots nearer to each other than this share of the range are one, as in `SplineSurface::through`.
const SAME_KNOT: f64 = 1e-9;

/// A net of points times their weights. In a sum a weight may be 0 or below; a surface needs all above 0.
#[derive(Clone, Debug)]
pub(super) struct Mixed {
    /// The degree and the knots along u, then along v.
    pub degree: [usize; 2],
    pub knots: [Vec<f64>; 2],
    /// `net[i * count_v + j]`.
    pub net: Vec<Weighted>,
}

impl Mixed {
    pub fn of(surface: &SplineSurface) -> Mixed {
        Mixed {
            degree: [surface.degree_u, surface.degree_v],
            knots: [surface.knots_u.clone(), surface.knots_v.clone()],
            net: join(&surface.points, &surface.weights),
        }
    }

    /// From rows along u and what belongs to v.
    pub fn along_u(rows: Rows, degree_v: usize, knots_v: Vec<f64>) -> Mixed {
        Mixed { degree: [rows.degree, degree_v], knots: [rows.knots, knots_v], net: rows.net }
    }

    /// u and v change places.
    pub fn swapped(self) -> Mixed {
        let count_v = self.count_v();
        let ([a, b], [k, l]) = (self.degree, self.knots);
        Mixed { degree: [b, a], knots: [l, k], net: Rows::turned(&self.net, count_v) }
    }

    pub fn count_v(&self) -> usize {
        self.knots[1].len() - self.degree[1] - 1
    }

    fn change_u(self, change: &dyn Fn(&mut Rows)) -> Mixed {
        let width = self.count_v();
        let (degree_v, [knots_u, knots_v]) = (self.degree[1], self.knots);
        let mut rows = Rows { degree: self.degree[0], knots: knots_u, width, net: self.net };
        change(&mut rows);
        Mixed::along_u(rows, degree_v, knots_v)
    }

    /// The sum of several nets over the same range, each times its number, after all have got the same degrees and knots.
    pub fn sum(parts: Vec<(Mixed, f64)>) -> Mixed {
        let mut parts = parts;
        for _ in 0..2 {
            let (degree, knots) = common(&parts);
            parts = parts
                .into_iter()
                .map(|(mut mixed, factor)| {
                    mixed.knots[0].iter_mut().for_each(|knot| *knot = nearest(&knots, *knot));
                    let mixed = mixed.change_u(&|rows| {
                        while rows.degree < degree {
                            rows.raise();
                        }
                        rows.add_knots(&knots);
                    });
                    (mixed.swapped(), factor)
                })
                .collect();
        }
        let mut sum = Mixed { net: vec![Weighted::ZERO; parts[0].0.net.len()], ..parts[0].0.clone() };
        for (mixed, factor) in &parts {
            for (total, point) in sum.net.iter_mut().zip(&mixed.net) {
                *total = total.add(*point, *factor);
            }
        }
        sum
    }

    /// The surface with this net. Without `weighted` all weights have to be 1 already.
    pub fn surface(self, weighted: bool) -> Result<SplineSurface> {
        if weighted && !self.net.iter().all(|q| q.w > 1e-9) {
            return Err(Error::refused(
                "the borders are arcs so wide that the surface between them would need weights of 0; divide them",
            ));
        }
        let even = self.net.iter().all(|q| (q.w - 1.0).abs() < 1e-14);
        let (points, weights) = part(&self.net, weighted && !even);
        let ([degree_u, degree_v], [knots_u, knots_v]) = (self.degree, self.knots);
        let surface = SplineSurface { degree_u, degree_v, knots_u, knots_v, points, weights };
        surface.check().map_err(Error::refused)?;
        Ok(surface)
    }
}

/// The highest degree along u and all knots, each as often as the part needs it that has it most often.
fn common(parts: &[(Mixed, f64)]) -> (usize, Vec<f64>) {
    let degree = parts.iter().map(|(mixed, _)| mixed.degree[0]).max().unwrap_or(1);
    let mut places: Vec<f64> = parts.iter().flat_map(|(mixed, _)| mixed.knots[0].iter().copied()).collect();
    places.sort_by(f64::total_cmp);
    let range = places[places.len() - 1] - places[0];
    places.dedup_by(|b, a| *b - *a <= SAME_KNOT * range);
    let times = |place: f64| {
        let own = |(mixed, _): &(Mixed, f64)| {
            let count = mixed.knots[0].iter().filter(|&&knot| nearest(&places, knot) == place).count();
            if count == 0 { 0 } else { count + degree - mixed.degree[0] }
        };
        parts.iter().map(own).max().unwrap_or(0)
    };
    let knots = places.iter().flat_map(|&place| std::iter::repeat_n(place, times(place))).collect();
    (degree, knots)
}

/// The place in a rising list that is nearest to a number.
fn nearest(places: &[f64], t: f64) -> f64 {
    let behind = places.partition_point(|&place| place < t);
    let before = places[behind.saturating_sub(1)];
    match places.get(behind) {
        Some(&place) if place - t <= t - before || behind == 0 => place,
        _ => before,
    }
}
