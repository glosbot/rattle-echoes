// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The derivatives of a spline surface at very many places that lie side by side.

use super::basis::{shares_in, span};
use crate::{Derivatives, SplineSurface};
use num::Vec3;
use std::cell::RefCell;

/// Up to this degree a piece is held as a polynomial. Others are asked anew at each place.
const HIGHEST: usize = 3;

/// The powers of a coordinate that count: one more than the degree.
const POWERS: usize = HIGHEST + 1;

/// x, y and z times the weight, and the weight.
type Four = [f64; 4];

/// A spline surface that keeps the piece in which the last place lay as a polynomial. Another place in that piece costs a
/// third of what `SplineSurface::derivatives` takes, and gives the same but for the rounding.
pub struct Walker<'a> {
    surface: &'a SplineSurface,
    piece: RefCell<Option<Piece>>,
}

/// One piece, written around its middle, with -1 to 1 from one border to the other.
struct Piece {
    from: [f64; 2],
    to: [f64; 2],
    middle: [f64; 2],
    /// One over half the width.
    scale: [f64; 2],
    /// Which power of u, then which of v.
    parts: [[Four; POWERS]; POWERS],
}

impl<'a> Walker<'a> {
    /// Ready to be asked.
    pub fn new(surface: &'a SplineSurface) -> Walker<'a> {
        Walker { surface, piece: RefCell::new(None) }
    }

    /// The same as `SplineSurface::derivatives`.
    pub fn derivatives(&self, u: f64, v: f64) -> Derivatives {
        if self.surface.degree_u > HIGHEST || self.surface.degree_v > HIGHEST {
            return self.surface.derivatives(u, v);
        }
        let mut piece = self.piece.borrow_mut();
        match &*piece {
            Some(piece) if piece.has(u, v) => piece.derivatives(u, v),
            _ => piece.insert(Piece::new(self.surface, u, v)).derivatives(u, v),
        }
    }
}

impl Piece {
    fn new(surface: &SplineSurface, u: f64, v: f64) -> Piece {
        let (knots_u, knots_v) = (&surface.knots_u, &surface.knots_v);
        let (span_u, span_v) = (span(knots_u, surface.degree_u, u), span(knots_v, surface.degree_v, v));
        let from = [knots_u[span_u], knots_v[span_v]];
        let to = [knots_u[span_u + 1], knots_v[span_v + 1]];
        let middle = [0, 1].map(|k| (from[k] + to[k]) / 2.0);
        let half = [0, 1].map(|k| (to[k] - from[k]) / 2.0);
        // All derivatives in the middle, each over its factorial, are the parts of the polynomial
        let mut rows_u: [[f64; POWERS]; POWERS] = shares_in(knots_u, surface.degree_u, span_u, middle[0]);
        let mut rows_v: [[f64; POWERS]; POWERS] = shares_in(knots_v, surface.degree_v, span_v, middle[1]);
        for (rows, half) in [(&mut rows_u, half[0]), (&mut rows_v, half[1])] {
            let mut size = 1.0;
            for (power, row) in rows.iter_mut().enumerate().skip(1) {
                size *= half / power as f64;
                *row = row.map(|share| share * size);
            }
        }
        let mut parts = [[[0.0; 4]; POWERS]; POWERS];
        for i in 0..=surface.degree_u {
            for j in 0..=surface.degree_v {
                let at = (span_u - surface.degree_u + i) * surface.count_v() + span_v - surface.degree_v + j;
                let weight = surface.weights.get(at).copied().unwrap_or(1.0);
                let p = surface.points[at] * weight;
                for (parts, row_u) in parts.iter_mut().zip(&rows_u) {
                    for (part, row_v) in parts.iter_mut().zip(&rows_v) {
                        *part = plus(*part, [p.x, p.y, p.z, weight], row_u[i] * row_v[j]);
                    }
                }
            }
        }
        Piece { from, to, middle, scale: half.map(|half| 1.0 / half), parts }
    }

    fn has(&self, u: f64, v: f64) -> bool {
        u >= self.from[0] && u < self.to[0] && v >= self.from[1] && v < self.to[1]
    }

    fn derivatives(&self, u: f64, v: f64) -> Derivatives {
        let (s, t) = ((u - self.middle[0]) * self.scale[0], (v - self.middle[1]) * self.scale[1]);
        let lines = self.parts.map(|line| along(line, t, self.scale[1]));
        let [p, by_u, by_uu] = along(lines.map(|line| line[0]), s, self.scale[0]);
        let [by_v, by_uv, _] = along(lines.map(|line| line[1]), s, self.scale[0]);
        let [by_vv, ..] = along(lines.map(|line| line[2]), s, self.scale[0]);
        let vector = |four: Four| Vec3::new(four[0], four[1], four[2]);
        let part = 1.0 / p[3];
        let point = vector(p) * part;
        let u = (vector(by_u) - point * by_u[3]) * part;
        let v = (vector(by_v) - point * by_v[3]) * part;
        Derivatives {
            point,
            u,
            v,
            uu: (vector(by_uu) - u * (2.0 * by_u[3]) - point * by_uu[3]) * part,
            uv: (vector(by_uv) - v * by_u[3] - u * by_v[3] - point * by_uv[3]) * part,
            vv: (vector(by_vv) - v * (2.0 * by_v[3]) - point * by_vv[3]) * part,
        }
    }
}

#[inline(always)]
fn plus(a: Four, b: Four, times: f64) -> Four {
    [a[0] + b[0] * times, a[1] + b[1] * times, a[2] + b[2] * times, a[3] + b[3] * times]
}

/// The value of a polynomial and its first two derivatives.
#[inline(always)]
fn along(parts: [Four; POWERS], t: f64, scale: f64) -> [Four; 3] {
    let [a, b, c, d] = parts;
    let none = [0.0; 4];
    let value = plus(a, plus(b, plus(c, d, t), t), t);
    let first = plus(b, plus(plus(none, c, 2.0), d, 3.0 * t), t);
    let second = plus(plus(none, c, 2.0), d, 6.0 * t);
    [value, plus(none, first, scale), plus(none, second, scale * scale)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without weights and with them, at knots, at the ends and beyond them, in every degree.
    #[test]
    fn a_walker_gives_the_same() {
        let knots = |degree: usize| {
            let mut knots = vec![0.0; degree + 1];
            knots.extend([0.7, 1.5, 1.6]);
            knots.extend(vec![4.0; degree + 1]);
            knots
        };
        for (degree_u, degree_v) in [(1, 1), (1, 3), (2, 2), (2, 3), (3, 1), (3, 3), (4, 2)] {
            for weighted in [false, true] {
                let (count_u, count_v) = (degree_u + 4, degree_v + 4);
                let wave = |i: usize| (i as f64 * 1.7).sin();
                let points = (0..count_u * count_v)
                    .map(|k| Vec3::new((k / count_v) as f64 + 100.0, (k % count_v) as f64, wave(k)))
                    .collect();
                let weights = if weighted {
                    (0..count_u * count_v).map(|k| 1.0 + 0.3 * wave(k + 5)).collect()
                } else {
                    Vec::new()
                };
                let (knots_u, knots_v) = (knots(degree_u), knots(degree_v));
                let surface = SplineSurface { degree_u, degree_v, knots_u, knots_v, points, weights };
                surface.check().expect("a surface");
                let walker = Walker::new(&surface);
                for i in 0..=41 {
                    for j in 0..=41 {
                        let (u, v) = (f64::from(i) * 0.1, f64::from(j) * 0.1);
                        let (one, two) = (walker.derivatives(u, v), surface.derivatives(u, v));
                        let pairs = [
                            (one.point, two.point),
                            (one.u, two.u),
                            (one.v, two.v),
                            (one.uu, two.uu),
                            (one.uv, two.uv),
                            (one.vv, two.vv),
                        ];
                        for (one, two) in pairs {
                            let off = (one - two).length();
                            assert!(off < 1e-9, "{degree_u} {degree_v} {weighted} at {u} {v}: {off}");
                        }
                    }
                }
            }
        }
    }
}
