// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of a surface with 16 points: cubic in both directions.
//!
//! `points[4 * i + j]` belongs to the i-th step along u and the j-th along v. A piece goes from 0 to 1 in both.

use crate::net::Net;
use num::Vec3;

/// A piece of cubic surface by its Bezier points.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bezier(pub [Vec3; 16]);

/// Four points of a cubic, seen as the function of three arguments that is even in all of them (its polar form): with all
/// three at t it gives the point at t.
fn polar(line: [Vec3; 4], at: [f64; 3]) -> Vec3 {
    let mix = |a: Vec3, b: Vec3, t: f64| a * (1.0 - t) + b * t;
    let [a, b, c, d] = line;
    let (a, b, c) = (mix(a, b, at[0]), mix(b, c, at[0]), mix(c, d, at[0]));
    let (a, b) = (mix(a, b, at[1]), mix(b, c, at[1]));
    mix(a, b, at[2])
}

/// The Bezier points of one cubic between the second and the third of four points of an even spline.
fn from_even([a, b, c, d]: [Vec3; 4]) -> [Vec3; 4] {
    let (first, second) = ((b * 2.0 + c) / 3.0, (b + c * 2.0) / 3.0);
    [(a + b * 4.0 + c) / 6.0, first, second, (b + c * 4.0 + d) / 6.0]
}

impl Bezier {
    /// A change of the four points of each row and then of each column.
    fn changed(&self, change: impl Fn([Vec3; 4]) -> [Vec3; 4]) -> Bezier {
        let mut points = self.0;
        for i in 0..4 {
            let row = change([0, 1, 2, 3].map(|j| points[4 * i + j]));
            (0..4).for_each(|j| points[4 * i + j] = row[j]);
        }
        for j in 0..4 {
            let column = change([0, 1, 2, 3].map(|i| points[4 * i + j]));
            (0..4).for_each(|i| points[4 * i + j] = column[i]);
        }
        Bezier(points)
    }

    /// The polar form in both directions.
    pub fn polar(&self, u: [f64; 3], v: [f64; 3]) -> Vec3 {
        polar([0, 1, 2, 3].map(|i| polar([0, 1, 2, 3].map(|j| self.0[4 * i + j]), v)), u)
    }

    pub fn point(&self, u: f64, v: f64) -> Vec3 {
        self.polar([u; 3], [v; 3])
    }

    /// The point and the slopes along u and v.
    pub fn slopes(&self, u: f64, v: f64) -> [Vec3; 3] {
        let along = |u: [f64; 3], v: [f64; 3]| self.polar(u, v);
        let slope_u = along([u, u, 1.0], [v; 3]) - along([u, u, 0.0], [v; 3]);
        let slope_v = along([u; 3], [v, v, 1.0]) - along([u; 3], [v, v, 0.0]);
        [self.point(u, v), slope_u * 3.0, slope_v * 3.0]
    }

    /// The direction of its normal, u x v.
    pub fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        let [_, along_u, along_v] = self.slopes(u, v);
        let across = along_u.cross(along_v);
        // Less than this is rounding
        across.unit().filter(|_| across.length() > 1e-9 * along_u.length() * along_v.length())
    }

    /// The same piece seen from another corner: the corner with this number (0, 0), (1, 0), (1, 1), (0, 1) becomes the
    /// first, and u runs to the corner after it.
    pub fn turned(&self, corner: usize) -> Bezier {
        let mut points = self.0;
        for i in 0..4 {
            for j in 0..4 {
                let (a, b) = match corner % 4 {
                    0 => (i, j),
                    1 => (3 - j, i),
                    2 => (3 - i, 3 - j),
                    _ => (j, 3 - i),
                };
                points[4 * i + j] = self.0[4 * a + b];
            }
        }
        Bezier(points)
    }

    /// The place on it that is nearest to a point, from a place near it: its parameters, which may leave the piece by a
    /// little, and the vector from there to the point.
    pub fn foot(&self, p: Vec3, (mut u, mut v): (f64, f64)) -> (f64, f64, Vec3) {
        for _ in 0..20 {
            let [q, along_u, along_v] = self.slopes(u, v);
            let (a, b, c) = (along_u.dot(along_u), along_u.dot(along_v), along_v.dot(along_v));
            let (x, y) = (along_u.dot(p - q), along_v.dot(p - q));
            let size = a * c - b * b;
            if !(size > 1e-18 * a * c) {
                break;
            }
            let (du, dv) = ((x * c - y * b) / size, (y * a - x * b) / size);
            let (from_u, from_v) = (u, v);
            (u, v) = ((u + du).clamp(0.0, 1.0), (v + dv).clamp(0.0, 1.0));
            if (u - from_u).abs() + (v - from_v).abs() < 1e-13 {
                break;
            }
        }
        (u, v, p - self.point(u, v))
    }
}

/// The piece of surface that belongs to a face, when it is one cubic: four corners in each of which four faces meet, or two
/// between sharp edges, or one in a corner that stays sharp. `None` when it is none, or not yet.
pub(crate) fn regular(net: &Net, face: u32) -> Option<Bezier> {
    let corners = net.four(face)?;
    let around = corners.map(|point| looks(net, face, point));
    for (look, point) in around.iter().zip(corners) {
        let near = net.faces_at(point).iter().all(|f| net.face(*f).len() == 4);
        if !matches!(look, Look::Even) || !net.nodes[point as usize].whole || !near {
            return None;
        }
    }
    // The points of the net around the face, those of the face in the middle. First what is there, then what mirrors it.
    let mut grid: [Option<Vec3>; 16] = [None; 16];
    let inner = [(1, 1), (2, 1), (2, 2), (1, 2)];
    let place = |i: u32| net.place(i);
    for (k, (i, j)) in inner.into_iter().enumerate() {
        grid[4 * i + j] = Some(place(corners[k]));
    }
    let sides = net.sides(face);
    let is_sharp = |side: usize| net.edges[sides[side] as usize].sharp > 0.0;
    for k in 0..4 {
        if is_sharp(k) {
            continue;
        }
        // The face beyond this side, and its two far corners: beside this corner and beside the next one
        let beside = net.across(sides[k], face)?;
        let other = net.four(beside)?;
        let at = other.iter().position(|p| *p == corners[k])?;
        let (near, next) = (other[(at + 1) % 4], other[(at + 2) % 4]);
        let (first, second) = [((1, 0), (2, 0)), ((3, 1), (3, 2)), ((2, 3), (1, 3)), ((0, 2), (0, 1))][k];
        grid[4 * first.0 + first.1] = Some(place(near));
        grid[4 * second.0 + second.1] = Some(place(next));
        // The face around the corner, beyond this side and the one before
        if !is_sharp((k + 3) % 4) {
            let step = net.sides(beside)[at];
            let diagonal = net.four(net.across(step, beside)?)?;
            let at = diagonal.iter().position(|p| *p == corners[k])?;
            let (i, j) = [(0, 0), (3, 0), (3, 3), (0, 3)][k];
            grid[4 * i + j] = Some(place(diagonal[(at + 2) % 4]));
        }
    }
    // Beyond a sharp side the net goes on straight; twice, for a corner beyond two such sides
    for _ in 0..2 {
        for side in (0..4).filter(|side| is_sharp(*side)) {
            for t in 0..4 {
                let (out, middle, inside) = [
                    (4 * t, 4 * t + 1, 4 * t + 2),
                    (12 + t, 8 + t, 4 + t),
                    (4 * t + 3, 4 * t + 2, 4 * t + 1),
                    (t, 4 + t, 8 + t),
                ][side];
                if let (None, Some(a), Some(b)) = (grid[out], grid[middle], grid[inside]) {
                    grid[out] = Some(a * 2.0 - b);
                }
            }
        }
    }
    let mut points = [Vec3::ZERO; 16];
    for (to, from) in points.iter_mut().zip(grid) {
        *to = from?;
    }
    Some(Bezier(points).changed(from_even))
}

/// What the surface does in a corner of a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Look {
    /// The face is one cubic there.
    Even,
    /// Not yet: something is still sharp for some steps.
    Later,
    /// It never will be: a special point.
    Special,
}

pub(crate) fn looks(net: &Net, face: u32, point: u32) -> Look {
    let finite = |sharp: f64| sharp > 0.0 && sharp < f64::INFINITY;
    let mut edges = net.edges_at(point).iter().map(|e| net.edges[*e as usize].sharp);
    if finite(net.nodes[point as usize].sharp) || edges.any(finite) {
        return Look::Later;
    }
    let sharp = net.edges_at(point).iter().filter(|e| net.edges[**e as usize].sharp > 0.0).count();
    let is_corner = net.nodes[point as usize].sharp > 0.0;
    let faces = || net.sector(point, face).faces.len();
    let even = match (sharp, is_corner) {
        (0, false) => net.faces_at(point).len() == 4,
        (2, false) => faces() == 2,
        (0 | 1, _) => false,
        _ => faces() == 1,
    };
    if even { Look::Even } else { Look::Special }
}
