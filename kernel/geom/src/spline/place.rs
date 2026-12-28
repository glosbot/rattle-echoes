// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A place on a spline surface: its point, the derivatives there and the normal.

use super::basis::{shares, span};
use crate::{Derivatives, SplineSurface};
use num::Vec3;

impl SplineSurface {
    /// The point at the parameters u and v.
    pub fn point(&self, u: f64, v: f64) -> Vec3 {
        let (sums, weights) = self.mixed::<1>(self.piece_at(u, v), u, v);
        if self.weights.is_empty() { sums[0] } else { sums[0] / weights[0] }
    }

    /// The knots `span_u` and `span_v` with which the piece at a place begins.
    fn piece_at(&self, u: f64, v: f64) -> (usize, usize) {
        (span(&self.knots_u, self.degree_u, u), span(&self.knots_v, self.degree_v, v))
    }

    /// The points that count at a place, summed with their shares and with the derivatives of these, and the sums of the
    /// weights: in the order of `Derivatives`, those of less than `ROWS` derivatives. The others stay 0.
    fn mixed<const ROWS: usize>(&self, (span_u, span_v): (usize, usize), u: f64, v: f64) -> ([Vec3; 6], [f64; 6]) {
        let rows_u: [_; ROWS] = shares(&self.knots_u, self.degree_u, span_u, u);
        let rows_v: [_; ROWS] = shares(&self.knots_v, self.degree_v, span_v, v);
        let count_v = self.count_v();
        let first_v = span_v - self.degree_v;
        // The order of the derivatives along u and along v
        let orders = [(0, 0), (1, 0), (0, 1), (2, 0), (1, 1), (0, 2)];
        let mut sums = [Vec3::ZERO; 6];
        let mut weights = [0.0; 6];
        for i in 0..=self.degree_u {
            let row = (span_u - self.degree_u + i) * count_v + first_v;
            let mut line = [Vec3::ZERO; ROWS];
            let mut line_weights = [0.0; ROWS];
            for j in 0..=self.degree_v {
                let point = self.points[row + j];
                let weight = if self.weights.is_empty() { 1.0 } else { self.weights[row + j] };
                for k in 0..ROWS {
                    let share = rows_v[k][j] * weight;
                    line[k] = line[k] + point * share;
                    line_weights[k] += share;
                }
            }
            for (k, (along_u, along_v)) in orders.into_iter().take(ROWS * (ROWS + 1) / 2).enumerate() {
                sums[k] = sums[k] + line[along_v] * rows_u[along_u][i];
                weights[k] += line_weights[along_v] * rows_u[along_u][i];
            }
        }
        (sums, weights)
    }

    /// The point with its derivatives. At a kink those of the piece behind it.
    pub fn derivatives(&self, u: f64, v: f64) -> Derivatives {
        let (span_u, span_v) = self.piece_at(u, v);
        self.derivatives_in(span_u, span_v, u, v)
    }

    /// The same with the piece that begins at the knots `span_u` and `span_v`.
    pub(crate) fn derivatives_in(&self, span_u: usize, span_v: usize, u: f64, v: f64) -> Derivatives {
        let (sums, weights) = self.mixed::<3>((span_u, span_v), u, v);
        if self.weights.is_empty() {
            let [point, u, v, uu, uv, vv] = sums;
            return Derivatives { point, u, v, uu, uv, vv };
        }
        let [w, wu, wv, wuu, wuv, wvv] = weights;
        let point = sums[0] / w;
        let u = (sums[1] - point * wu) / w;
        let v = (sums[2] - point * wv) / w;
        Derivatives {
            point,
            u,
            v,
            uu: (sums[3] - u * (2.0 * wu) - point * wuu) / w,
            uv: (sums[4] - v * wu - u * wv - point * wuv) / w,
            vv: (sums[5] - v * (2.0 * wv) - point * wvv) / w,
        }
    }

    /// The direction u x v with length 1. Where an edge shrinks to a point, the direction to which the normals beside
    /// that place tend. `None` where there is none, as at the tip of a cone.
    pub fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        self.point_and_normal(u, v).1
    }

    /// `point` and `normal` together, which costs no more than the normal alone.
    pub fn point_and_normal(&self, u: f64, v: f64) -> (Vec3, Option<Vec3>) {
        let (span_u, span_v) = self.piece_at(u, v);
        let (sums, weights) = self.mixed::<2>((span_u, span_v), u, v);
        let [mut point, mut along_u, mut along_v, ..] = sums;
        if !self.weights.is_empty() {
            point = point / weights[0];
            along_u = (along_u - point * weights[1]) / weights[0];
            along_v = (along_v - point * weights[2]) / weights[0];
        }
        // Nearly everywhere both derivatives stand clear of the rounding of the points around the place
        let across = along_u.cross(along_v);
        let step_u = self.knots_u[span_u + 1] - self.knots_u[span_u];
        let step_v = self.knots_v[span_v + 1] - self.knots_v[span_v];
        let noise = 1e-9 * self.reach(span_u, span_v);
        let is_clear = along_u.length() * step_u > noise
            && along_v.length() * step_v > noise
            && across.length() > 1e-6 * along_u.length() * along_v.length();
        let normal =
            if is_clear { across.unit() } else { self.normal_of(&self.derivatives_in(span_u, span_v, u, v), u, v) };
        (point, normal)
    }

    /// The normal at a place where the derivatives may be too short to tell it.
    fn normal_of(&self, d: &Derivatives, u: f64, v: f64) -> Option<Vec3> {
        let across = d.u.cross(d.v);
        let (size_u, size_v) = (self.size(true), self.size(false));
        let (long_u, long_v) = (d.u.length() > 1e-9 * size_u, d.v.length() > 1e-9 * size_v);
        if long_u && long_v && across.length() > 1e-9 * d.u.length() * d.v.length() {
            return across.unit();
        }
        // The normal beside the place, first in the direction that leads into the surface
        let (first_u, last_u) = self.domain_u();
        let (first_v, last_v) = self.domain_v();
        let into = |t: f64, first: f64, last: f64| if t - first < last - t { 1.0 } else { -1.0 };
        let (into_u, into_v) = (into(u, first_u, last_u), into(v, first_v, last_v));
        let tends = if !long_u && long_v {
            // Beside it u grows like uv
            self.agrees(u, v, (d.uv * into_v).cross(d.v), into_u, into_v)
        } else if long_u && !long_v {
            self.agrees(u, v, d.u.cross(d.uv * into_u), into_u, into_v)
        } else {
            None
        };
        tends.or_else(|| {
            let step = 1e-6;
            let (u, v) = (u + into_u * step * (last_u - first_u), v + into_v * step * (last_v - first_v));
            let near = self.derivatives(u, v);
            let far = self.derivatives(u + into_u * step * (last_u - first_u), v + into_v * step * (last_v - first_v));
            let (one, two) = (near.u.cross(near.v).unit()?, far.u.cross(far.v).unit()?);
            // Twice as far away it is still nearly the same: then this is the direction to which it tends
            if one.dot(two) > 0.9999 { Some(one) } else { None }
        })
    }

    /// `normal` with length 1, when the normals at both sides of a pole tend to it.
    fn agrees(&self, u: f64, v: f64, normal: Vec3, into_u: f64, into_v: f64) -> Option<Vec3> {
        let normal = normal.unit()?;
        let (first_u, last_u) = self.domain_u();
        let (first_v, last_v) = self.domain_v();
        let step = 1e-5;
        let beside = self.derivatives(u + into_u * step * (last_u - first_u), v + into_v * step * (last_v - first_v));
        let there = beside.u.cross(beside.v).unit()?;
        if there.dot(normal) > 0.99 { Some(normal) } else { None }
    }

    /// How far the points that count in a piece are from the origin at most.
    fn reach(&self, span_u: usize, span_v: usize) -> f64 {
        let count_v = self.count_v();
        let mut result = 0.0f64;
        for i in span_u - self.degree_u..=span_u {
            for point in &self.points[i * count_v + span_v - self.degree_v..=i * count_v + span_v] {
                result = result.max(point.dot(*point));
            }
        }
        result.sqrt()
    }

    /// The largest derivative along one direction, roughly, from the points.
    pub(super) fn size(&self, along_u: bool) -> f64 {
        let (nu, nv) = (self.count_u(), self.count_v());
        let (step, last_u, last_v, (first, last)) =
            if along_u { (nv, nu - 1, nv, self.domain_u()) } else { (1, nu, nv - 1, self.domain_v()) };
        let mut longest = 0.0f64;
        for i in 0..last_u {
            for j in 0..last_v {
                longest = longest.max((self.points[i * nv + j + step] - self.points[i * nv + j]).length());
            }
        }
        longest / (last - first)
    }
}
