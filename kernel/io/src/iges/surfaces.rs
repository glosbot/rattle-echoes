// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces.

use super::Reader;
use super::curves::{by_length, pulled, thirds};
use super::file::Record;
use crate::Error;
use crate::brep::shared::base::Base;
use crate::brep::shared::wave::Wave;
use crate::step::spline;
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Matrix, Vec3};
use std::sync::Arc;

/// Angles of u and v on surfaces with names of their own come in degrees.
const DEGREE: f64 = std::f64::consts::PI / 180.0;

/// A surface with the parameters of the file.
#[derive(Clone, Debug)]
pub struct Skin {
    pub base: Base,
    /// From where to where u and v go. `None` for one that goes on without end, or around.
    pub range: Option<[(f64, f64); 2]>,
    /// The file has the same u and v as `base`: not for a surface from a curve of several pieces, and not for a plane.
    pub is_exact: bool,
}

/// The types of entries that `surface` reads.
pub fn is_surface(kind: i64) -> bool {
    matches!(kind, 108 | 114 | 118 | 120 | 122 | 128 | 140 | 190 | 192 | 194 | 196 | 198)
}

impl Reader<'_> {
    /// A surface, moved by its own place and then by `outer`.
    pub fn surface(&mut self, number: i64, outer: &Matrix) -> Result<Skin, Error> {
        let skin = self.own_surface(number, 0)?;
        let place = self.place(number)?.then(outer);
        if place == Matrix::IDENTITY {
            return Ok(skin);
        }
        let base = skin.base.moved(&place).ok_or_else(|| self.file.error(number, "it is stretched by its place"))?;
        Ok(Skin { base, ..skin })
    }

    fn own_surface(&mut self, number: i64, depth: usize) -> Result<Skin, Error> {
        let record = self.record(number)?;
        let file = &self.file;
        let wrong = |what: String| file.error(number, what);
        let still = Matrix::IDENTITY;
        let own = |base: Base| Skin { base, range: None, is_exact: true };
        Ok(match record.kind {
            108 => {
                let normal = record.point(0).map_err(wrong)?;
                let size = normal.length();
                let far = record.number(3).map_err(wrong)?;
                let frame = Frame::around(normal * (far / (size * size)), normal)
                    .ok_or_else(|| wrong("a plane without a normal".into()))?;
                Skin { is_exact: false, ..own(Base::Own(Surface::Plane { frame })) }
            }
            114 => {
                let (surface, range) = cubic(&record).map_err(wrong)?;
                Skin { range: Some(range), ..own(Base::Own(Surface::Spline(Arc::new(surface)))) }
            }
            118 => {
                let one = record.whole(0).map_err(wrong)?;
                let two = record.whole(1).map_err(wrong)?;
                let is_turned = record.whole(2).map_err(wrong)? == 1;
                let ((one, a), (two, b)) = (self.single(one, &still)?, self.single(two, &still)?);
                let (one, two) = if record.form == 1 {
                    (one, two)
                } else {
                    let wrong = |what: String| self.file.error(number, what);
                    (by_length(one).map_err(wrong)?, by_length(two).map_err(wrong)?)
                };
                let (from, to) = if is_turned { (two.to, two.from) } else { (two.from, two.to) };
                let curves = Box::new([(one.wave, one.from, one.to), (two.wave, from, to)]);
                Skin { base: Base::Ruled { curves }, range: Some([(0.0, 1.0); 2]), is_exact: a && b }
            }
            120 => {
                let (axis, curve) = (record.whole(0).map_err(wrong)?, record.whole(1).map_err(wrong)?);
                let (from, to) = (record.number(2).map_err(wrong)?, record.number(3).map_err(wrong)?);
                let (axis, _) = self.single(axis, &still)?;
                let (curve, is_exact) = self.single(curve, &still)?;
                let [a, b] = axis.ends();
                let axis =
                    Frame::around(a, b - a).ok_or_else(|| self.file.error(number, "an axis without a direction"))?;
                let along = (curve.from, curve.to);
                let base = Base::Turned { curve: curve.part(), axis, turn: (from.min(to), from.max(to)) };
                // The curve comes first in a file
                let base = Base::Mapped { base: Box::new(base), swap: true, u: [1.0, 0.0], v: [1.0, 0.0] };
                Skin { base, range: Some([along, (from, to)]), is_exact }
            }
            122 => {
                let curve = record.whole(0).map_err(wrong)?;
                let end = record.point(1).map_err(wrong)?;
                let (curve, is_exact) = self.single(curve, &still)?;
                let way = end - curve.ends()[0];
                let (from, to) = (curve.from, curve.to);
                let curve = Wave::Scaled(Box::new(curve.part()), to - from, from);
                Skin { base: Base::Pushed { curve, way }, range: Some([(0.0, 1.0); 2]), is_exact }
            }
            128 => {
                let (surface, range) = rational(&record).map_err(wrong)?;
                Skin { range: Some(range), ..own(Base::Own(Surface::Spline(Arc::new(surface)))) }
            }
            140 => {
                let normal = record.point(0).map_err(wrong)?;
                let by = record.number(3).map_err(wrong)?;
                let base = record.whole(4).map_err(wrong)?;
                if depth > 5 {
                    return Err(wrong("a surface beside too many others".into()));
                }
                let inner = self.own_surface(base, depth + 1)?;
                let place = self.place(base)?;
                let moved =
                    inner.base.moved(&place).ok_or_else(|| self.file.error(base, "it is stretched by its place"))?;
                // The normal of the file says which side is meant
                let [u, v] = inner.range.unwrap_or([(0.0, 1.0); 2]).map(|(low, high)| (low + high) / 2.0);
                let spot = moved.at(u, v);
                let by = if spot.u.cross(spot.v).dot(normal) < 0.0 { -by } else { by };
                Skin { base: Base::Beside(Box::new(moved), by), ..inner }
            }
            190..=198 => own(self.round(&record)?),
            _ => return Err(wrong("this should be a surface".into())),
        })
    }

    /// A plane, cylinder, cone, sphere or torus with names of their own.
    fn round(&mut self, record: &Record) -> Result<Base, Error> {
        let number = record.number;
        let wrong = |what: String| self.file.error(number, what);
        let whole = |i: usize| record.whole(i).map_err(wrong);
        let size = |i: usize| record.number(i).map_err(wrong);
        // Where the numbers of the point, the axis and the direction of u = 0 are, and the sizes
        let (axis, along, sizes) = match record.kind {
            190 => (Some(whole(1)?), 2, vec![]),
            192 => (Some(whole(1)?), 3, vec![size(2)?]),
            194 => (Some(whole(1)?), 4, vec![size(2)?, size(3)?]),
            196 => (if record.form == 1 { Some(whole(2)?) } else { None }, 3, vec![size(1)?]),
            _ => (Some(whole(1)?), 4, vec![size(2)?, size(3)?]),
        };
        let (point, along) = (whole(0)?, if record.form == 1 { Some(whole(along)?) } else { None });
        let origin = match self.points(point, &Matrix::IDENTITY)?.as_deref() {
            Some([p]) => *p,
            _ => return Err(self.file.error(number, "its place is no point")),
        };
        let z = match axis {
            Some(axis) => self.direction(axis)?,
            None => Vec3::Z,
        };
        let frame = match along {
            Some(along) => Frame::new(origin, z, self.direction(along)?),
            None => Frame::around(origin, z),
        };
        let frame = frame.ok_or_else(|| self.file.error(number, "its two directions are the same"))?;
        let surface = match record.kind {
            190 => return Ok(Base::Own(Surface::Plane { frame })),
            192 => Surface::Cylinder { frame, radius: sizes[0] },
            194 => Surface::Cone { frame, radius: sizes[0], half_angle: sizes[1] * DEGREE },
            196 => Surface::Sphere { frame, radius: sizes[0] },
            _ => Surface::Torus { frame, major: sizes[0], minor: sizes[1] },
        };
        surface.check().map_err(|what| self.file.error(number, what))?;
        let (turn, straight) = ([DEGREE, 0.0], [1.0, 0.0]);
        let v = if matches!(record.kind, 192 | 194) { straight } else { turn };
        Ok(Base::Mapped { base: Box::new(Base::Own(surface)), swap: false, u: turn, v })
    }

    fn direction(&mut self, number: i64) -> Result<Vec3, Error> {
        let record = self.record(number)?;
        let place = self.place(number)?;
        let v = record.point(0).map_err(|what| self.file.error(number, what))?;
        let v = if record.kind == 123 { place.vector(v).unit() } else { None };
        v.ok_or_else(|| self.file.error(number, "this should be a direction with a length"))
    }
}

impl Skin {
    /// The border of the whole surface, as a face without one has it: its four sides, but for those that are a point.
    /// Empty where it goes around without an end.
    pub fn sides(&self) -> Result<Vec<Vec<Segment>>, String> {
        let Some([(a, b), (c, d)]) = self.range else {
            let mut base = &self.base;
            while let Base::Mapped { base: inner, .. } = base {
                base = inner;
            }
            return match base {
                Base::Own(Surface::Sphere { .. } | Surface::Torus { .. }) => Ok(Vec::new()),
                _ => Err("a surface without a border, which has no end".into()),
            };
        };
        let corners = [[a, c], [b, c], [b, d], [a, d]];
        let mut curves: Vec<Segment> = Vec::new();
        for i in 0..4 {
            let (from, to) = (corners[i], corners[(i + 1) % 4]);
            let at = |s: f64| self.base.at(from[0] + (to[0] - from[0]) * s, from[1] + (to[1] - from[1]) * s).p;
            if (1..=16).all(|i| (at(f64::from(i) / 16.0) - at(0.0)).length() < 1e-6) {
                continue;
            }
            let direction = Vec3::new(to[0] - from[0], to[1] - from[1], 0.0);
            let long = direction.length();
            let origin = Vec3::new(from[0], from[1], 0.0);
            let Some(direction) = direction.unit() else { return Err("a surface without a width".into()) };
            curves.push(self.base.curve(&Wave::Own(Curve::Line { origin, direction }), 0.0, long)?);
        }
        Ok(vec![curves])
    }
}

/// Pieces of degree 3 in both ways.
fn cubic(record: &Record) -> Result<(SplineSurface, [(f64, f64); 2]), String> {
    let (rows, row) = (record.count(2)?, record.count(3)?);
    if rows == 0 || row == 0 {
        return Err("a spline surface without a piece".into());
    }
    let list =
        |first: usize, count: usize| (first..first + count).map(|i| record.number(i)).collect::<Result<Vec<_>, _>>();
    let (us, vs) = (list(4, rows + 1)?, list(5 + rows, row + 1)?);
    let first = 6 + rows + row;
    let count_v = 3 * row + 1;
    let mut points = vec![Vec3::ZERO; (3 * rows + 1) * count_v];
    for i in 0..rows {
        for j in 0..row {
            // One more piece behind each row, and one more row, which say nothing
            let at = first + 48 * (i * (row + 1) + j);
            let (wide, high) = (us[i + 1] - us[i], vs[j + 1] - vs[j]);
            let mut axes = [[[0.0; 4]; 4]; 3];
            for (axis, net) in axes.iter_mut().enumerate() {
                // For each power of v the pulls along u, and then along v
                let mut lines = [[0.0; 4]; 4];
                for (k, line) in lines.iter_mut().enumerate() {
                    let numbers = list(at + 16 * axis + 4 * k, 4)?;
                    *line = pulled([numbers[0], numbers[1], numbers[2], numbers[3]], wide);
                }
                for (a, pulls) in net.iter_mut().enumerate() {
                    *pulls = pulled([lines[0][a], lines[1][a], lines[2][a], lines[3][a]], high);
                }
            }
            for a in 0..4 {
                for b in 0..4 {
                    points[(3 * i + a) * count_v + 3 * j + b] = Vec3::new(axes[0][a][b], axes[1][a][b], axes[2][a][b]);
                }
            }
        }
    }
    let (knots_u, knots_v) = (thirds(&us), thirds(&vs));
    let surface = SplineSurface { degree_u: 3, degree_v: 3, knots_u, knots_v, points, weights: Vec::new() };
    surface.check()?;
    let range = [surface.domain_u(), surface.domain_v()];
    Ok((surface, range))
}

fn rational(record: &Record) -> Result<(SplineSurface, [(f64, f64); 2]), String> {
    let (rows, row) = (record.count(0)? + 1, record.count(1)? + 1);
    let (degree_u, degree_v) = (record.count(2)?, record.count(3)?);
    let list =
        |first: usize, count: usize| (first..first + count).map(|i| record.number(i)).collect::<Result<Vec<_>, _>>();
    let knots_u = list(9, rows + degree_u + 1)?;
    let knots_v = list(9 + knots_u.len(), row + degree_v + 1)?;
    let first = 9 + knots_u.len() + knots_v.len();
    let count = rows * row;
    if record.values.len() < first + 4 * count {
        return Err("a spline surface that has fewer points than it says".into());
    }
    // u runs first in a file
    let (mut points, mut weights) = (Vec::with_capacity(count), Vec::with_capacity(count));
    for i in 0..rows {
        for j in 0..row {
            let at = j * rows + i;
            weights.push(record.number(first + at)?);
            points.push(record.point(first + count + 3 * at)?);
        }
    }
    let weights = spline::weights(weights, count)?;
    let surface = SplineSurface { degree_u, degree_v, knots_u, knots_v, points, weights };
    surface.check()?;
    let end = first + 4 * count;
    let whole = [surface.domain_u(), surface.domain_v()];
    let mut range =
        [(record.number(end)?, record.number(end + 1)?), (record.number(end + 2)?, record.number(end + 3)?)];
    for (range, whole) in range.iter_mut().zip(whole) {
        *range = (range.0.max(whole.0), range.1.min(whole.1));
        if range.0 >= range.1 {
            *range = whole;
        }
    }
    let surface = if range == whole { surface } else { surface.piece(range[0], range[1]) };
    Ok((surface, range))
}
