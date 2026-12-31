// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces as files have them, each with the u and v of the file.

use super::fit;
use super::wave::Wave;
use crate::step::spline;
use geom::patches::{Pairing, offset, ruled};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Matrix, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Directions and places that differ by less are the same, as a part of the size. Many files have ten digits.
const SAME: f64 = 1e-8;
/// So near to the exact one lies a surface beside a spline surface, in millimetres.
const BESIDE: f64 = 1e-5;
/// So exact is a curve in space that comes from one in u and v, in millimetres.
const EXACT: f64 = 1e-7;

/// A surface that keeps the parameters that the file gives it.
#[derive(Clone, Debug)]
pub enum Base {
    /// One of ours with the same parameters.
    Own(Surface),
    /// A curve, which is u, pushed along v times a vector.
    Pushed { curve: Wave, way: Vec3 },
    /// A curve, which is v, turned around the z axis of a frame by the angle u, which goes from the first to the second.
    Turned { curve: Wave, axis: Frame, turn: (f64, f64) },
    /// Straight lines from one curve to another. u runs from 0 to 1 along both, each between its two parameters.
    Ruled { curves: Box<[(Wave, f64, f64); 2]> },
    /// So many millimetres beside another one, on the side to which u × v points.
    Beside(Box<Base>, f64),
    /// Another one. `swap` changes u and v first, then each is multiplied and moved.
    Mapped { base: Box<Base>, swap: bool, u: [f64; 2], v: [f64; 2] },
}

/// A place of a surface: the point, and how it moves with u and with v.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub p: Vec3,
    pub u: Vec3,
    pub v: Vec3,
}

impl Base {
    /// The place that belongs to the u and v of the file.
    pub fn at(&self, u: f64, v: f64) -> Spot {
        match self {
            Base::Own(surface) => {
                let on = surface.derivatives(u, v);
                Spot { p: on.point, u: on.u, v: on.v }
            }
            Base::Pushed { curve, way } => {
                let (p, along) = curve.at(u);
                Spot { p: p + *way * v, u: along, v: *way }
            }
            Base::Turned { curve, axis, .. } => {
                let (p, along) = curve.at(v);
                let (sin, cos) = u.sin_cos();
                let turned = |d: Vec3| {
                    let up = axis.z * d.dot(axis.z);
                    up + (d - up) * cos + axis.z.cross(d) * sin
                };
                let arm = turned(p - axis.origin);
                Spot { p: axis.origin + arm, u: axis.z.cross(arm), v: turned(along) }
            }
            Base::Ruled { curves } => {
                let [one, two] = [&curves[0], &curves[1]].map(|(curve, from, to)| {
                    let (p, way) = curve.at(from + (to - from) * u);
                    (p, way * (to - from))
                });
                Spot { p: one.0 * (1.0 - v) + two.0 * v, u: one.1 * (1.0 - v) + two.1 * v, v: two.0 - one.0 }
            }
            Base::Beside(base, by) => {
                let point = |u: f64, v: f64| {
                    let on = base.at(u, v);
                    on.p + on.u.cross(on.v).unit().unwrap_or(Vec3::ZERO) * *by
                };
                let step = |t: f64| 1e-6 * (1.0 + t.abs());
                let (du, dv) = (step(u), step(v));
                Spot {
                    p: point(u, v),
                    u: (point(u + du, v) - point(u - du, v)) / (2.0 * du),
                    v: (point(u, v + dv) - point(u, v - dv)) / (2.0 * dv),
                }
            }
            Base::Mapped { base, swap, u: a, v: b } => {
                let (x, y) = if *swap { (v, u) } else { (u, v) };
                let on = base.at(a[0] * x + a[1], b[0] * y + b[1]);
                let (along_x, along_y) = (on.u * a[0], on.v * b[0]);
                if *swap { Spot { p: on.p, u: along_y, v: along_x } } else { Spot { p: on.p, u: along_x, v: along_y } }
            }
        }
    }

    /// The same surface as one of ours, and whether its normal points against u × v of the file. `near` are points of the
    /// face: a surface without end is made as long as they need, and they say on which side of a tip the face lies. `places`
    /// are some of the same in the u and v of the file, where it has them: a whole circle that is turned about its
    /// middle covers its ball twice, with both sides, and only they tell which one is meant.
    pub fn known(&self, near: &[Vec3], places: &[[f64; 2]]) -> Result<(Surface, bool), String> {
        let surface = self.surface(near)?;
        surface.check()?;
        let against =
            self.against(&surface, near, places).ok_or("a surface that has no normal, or two at each point")?;
        Ok((surface, against))
    }

    fn against(&self, surface: &Surface, near: &[Vec3], places: &[[f64; 2]]) -> Option<bool> {
        let tells = |p: Vec3, cross: Vec3, size: f64| {
            let foot = surface.nearest(p);
            let normal = surface.normal(foot.u, foot.v)?;
            let along = cross.dot(normal);
            (along.abs() > 0.5 * cross.length() && cross.length() > 1e-9 * size).then_some(along < 0.0)
        };
        if let Some((own, sign)) = self.own() {
            // At the point itself, because a cone turns over in its tip
            let at = |&p: &Vec3| {
                let foot = own.nearest(p);
                let on = own.derivatives(foot.u, foot.v);
                Some((p, on.u.cross(on.v) * sign, on.u.length() * on.v.length()))
            };
            // The farthest from its neighbour first: the first one can be the tip
            let far = |p: &Vec3| near.iter().map(|q| (*p - *q).length()).fold(0.0, f64::max);
            let mut order: Vec<&Vec3> = near.iter().take(64).collect();
            order.sort_by(|a, b| far(b).total_cmp(&far(a)));
            let places = order.into_iter().filter_map(at).chain([(0.7, 0.3), (0.2, 0.6)].map(|(u, v)| {
                let (u, v) = inside(own, u, v);
                let on = own.derivatives(u, v);
                (on.point, on.u.cross(on.v) * sign, on.u.length() * on.v.length())
            }));
            for (p, cross, size) in places {
                if size > 1e-9
                    && let Some(answer) = tells(p, cross, size)
                {
                    return Some(answer);
                }
            }
            return None;
        }
        let side = |u: f64, v: f64| {
            let on = self.at(u, v);
            tells(on.p, on.u.cross(on.v), on.u.length() * on.v.length())
        };
        // The middle first: the border itself can run through a tip
        if !places.is_empty() {
            let sum = places.iter().fold([0.0; 2], |sum, at| [sum[0] + at[0], sum[1] + at[1]]);
            let middle = sum.map(|sum| sum / places.len() as f64);
            if let Some(answer) = [middle].iter().chain(places).find_map(|at| side(at[0], at[1])) {
                return Some(answer);
            }
        }
        let (low, high) = self.spread();
        let mut answers = [0.37, 0.61, 0.13, 0.87, 0.5]
            .iter()
            .filter_map(|&s| side(low[0] + (high[0] - low[0]) * s, low[1] + (high[1] - low[1]) * (1.0 - s)));
        let first = answers.next()?;
        // A spline surface has the u and v of the file, and so one side
        (matches!(surface, Surface::Spline(_)) || answers.all(|other| other == first)).then_some(first)
    }

    /// One of ours below maps that only stretch, and the sign that they give to u × v.
    fn own(&self) -> Option<(&Surface, f64)> {
        match self {
            Base::Own(surface) => Some((surface, 1.0)),
            Base::Mapped { base, swap, u, v } => {
                let (surface, sign) = base.own()?;
                Some((surface, sign * (u[0] * v[0]).signum() * if *swap { -1.0 } else { 1.0 }))
            }
            _ => None,
        }
    }

    /// Some range of u and v where the surface is.
    fn spread(&self) -> ([f64; 2], [f64; 2]) {
        match self {
            Base::Own(Surface::Spline(spline)) => {
                let (u, v) = (spline.domain_u(), spline.domain_v());
                ([u.0, v.0], [u.1, v.1])
            }
            Base::Pushed { curve, .. } => {
                let (low, high) = curve.range().unwrap_or((-1.0, 1.0));
                ([low, 0.0], [high, 1.0])
            }
            Base::Turned { curve, turn, .. } => {
                let (low, high) = curve.range().unwrap_or((-1.0, 1.0));
                ([turn.0, low], [turn.1, high])
            }
            Base::Beside(base, _) => base.spread(),
            Base::Mapped { base, swap, u, v } => {
                let (low, high) = base.spread();
                let back = |t: f64, [a, b]: [f64; 2]| (t - b) / a;
                let (low, high) = ([back(low[0], *u), back(low[1], *v)], [back(high[0], *u), back(high[1], *v)]);
                if *swap { ([low[1], low[0]], [high[1], high[0]]) } else { (low, high) }
            }
            Base::Own(_) | Base::Ruled { .. } => ([0.0, 0.0], [1.0, 1.0]),
        }
    }

    fn surface(&self, near: &[Vec3]) -> Result<Surface, String> {
        match self {
            Base::Own(surface) => Ok(surface.clone()),
            Base::Mapped { base, .. } => base.surface(near),
            Base::Beside(base, by) => {
                let (surface, against) = base.known(near, &[])?;
                let by = if against { -by } else { *by };
                Ok(offset(&surface, by, BESIDE).map_err(|error| error.to_string())?.surface)
            }
            Base::Pushed { curve, way } => pushed(curve, *way, near),
            Base::Turned { curve, axis, turn } => turned(curve, axis, *turn, near),
            Base::Ruled { curves } => {
                // u is the same share of both, as the file has it. An arc as a spline has nearly its angle as parameter: that
                // is right beside an equal one, and beside others it is written anew
                let sweep = |(curve, from, to): &(Wave, f64, f64)| match curve.shape() {
                    Wave::Own(Curve::Circle { .. } | Curve::Ellipse { .. }) => Some((to - from).abs()),
                    Wave::Own(_) => Some(0.0),
                    _ => None,
                };
                let alike =
                    matches!([sweep(&curves[0]), sweep(&curves[1])], [Some(a), Some(b)] if (a - b).abs() < 1e-9);
                let [one, two] = [&curves[0], &curves[1]]
                    .map(|curve| if alike { curve.0.piece(curve.1, curve.2) } else { even(curve) });
                let surface = ruled(&one?, &two?, Pairing::Parameter).map_err(|error| error.to_string())?;
                Ok(Surface::Spline(Arc::new(surface)))
            }
        }
    }

    /// The curve in space that belongs to one in u and v, for `from` to `to` of its parameter. The exact line or circle
    /// where it is one, otherwise a spline within `EXACT` of it.
    pub fn curve(&self, path: &Wave, from: f64, to: f64) -> Result<Segment, String> {
        let at = |t: f64| {
            let (place, way) = path.at(t);
            let on = self.at(place.x, place.y);
            Some((on.p, on.u * way.x + on.v * way.y))
        };
        if from == to || !from.is_finite() || !to.is_finite() {
            return Err("a curve on a surface without a length".into());
        }
        if let Some(simple) = simple(&|t| at(t).map(|at| at.0), from, to) {
            return Ok(simple);
        }
        if let Base::Own(Surface::Plane { frame }) = self {
            let put = Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
            if let Some(moved) = path.moved(&put) {
                return moved.piece(from, to);
            }
        }
        let (low, high) = (from.min(to), from.max(to));
        let mut stops = path.stops(low, high);
        if stops.len() < 5 {
            stops = (0..=8).map(|i| if i == 8 { high } else { low + (high - low) * f64::from(i) / 8.0 }).collect();
        }
        let spline = fit::through(&at, &stops, &|a, b| (a - b).length() <= EXACT)
            .ok_or("a curve on a surface could not be followed")?;
        let (low, high) = spline.domain();
        let (start, end) = if from < to { (low, high) } else { (high, low) };
        Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
    }

    /// The surface where a matrix puts it, with the same u and v. `None` when the matrix does not keep shapes.
    pub fn moved(&self, matrix: &Matrix) -> Option<Base> {
        let scale = matrix.even_scale()?.abs();
        let is_mirror = matrix.determinant() < 0.0;
        Some(match self {
            Base::Own(surface) => {
                let moved = surface.moved(matrix)?;
                let lengths = |surface: &Surface| match surface {
                    Surface::Plane { .. } => [true, true],
                    Surface::Cylinder { .. } | Surface::Cone { .. } => [false, true],
                    _ => [false, false],
                };
                let [mut u, mut v] = lengths(surface).map(|is| [if is { scale } else { 1.0 }, 0.0]);
                if is_mirror {
                    match surface {
                        Surface::Plane { .. } => v[0] = -v[0],
                        Surface::Spline(spline) => {
                            let (first, last) = spline.domain_u();
                            u = [-1.0, first + last];
                        }
                        _ => u[0] = -1.0,
                    }
                }
                let base = Base::Own(moved);
                if u == [1.0, 0.0] && v == [1.0, 0.0] {
                    base
                } else {
                    Base::Mapped { base: Box::new(base), swap: false, u, v }
                }
            }
            Base::Pushed { curve, way } => Base::Pushed { curve: curve.moved(matrix)?, way: matrix.vector(*way) },
            Base::Turned { curve, axis, turn } => {
                let z = matrix.vector(axis.z);
                let z = if is_mirror { -z } else { z };
                let axis = Frame::around(matrix.point(axis.origin), z)?;
                Base::Turned { curve: curve.moved(matrix)?, axis, turn: *turn }
            }
            Base::Ruled { curves } => {
                let moved = |(curve, from, to): &(Wave, f64, f64)| Some((curve.moved(matrix)?, *from, *to));
                Base::Ruled { curves: Box::new([moved(&curves[0])?, moved(&curves[1])?]) }
            }
            Base::Beside(base, by) => {
                let by = if is_mirror { -by * scale } else { by * scale };
                Base::Beside(Box::new(base.moved(matrix)?), by)
            }
            Base::Mapped { base, swap, u, v } => {
                Base::Mapped { base: Box::new(base.moved(matrix)?), swap: *swap, u: *u, v: *v }
            }
        })
    }
}

/// A piece of a curve as a curve of ours that has the same parameter everywhere.
fn even((curve, from, to): &(Wave, f64, f64)) -> Result<Segment, String> {
    if let Wave::Own(Curve::Line { .. } | Curve::Spline(_)) = curve.shape() {
        return curve.piece(*from, *to);
    }
    let (low, high) = (from.min(*to), from.max(*to));
    let spline = fit::through(&|t| Some(curve.at(t)), &curve.stops(low, high), &|a, b| (a - b).length() <= EXACT)
        .ok_or("a border of a ruled surface could not be followed")?;
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start: *from, end: *to })
}

/// A place well inside of a surface.
fn inside(surface: &Surface, u: f64, v: f64) -> (f64, f64) {
    match surface {
        Surface::Spline(spline) => {
            let share = |(low, high): (f64, f64), s: f64| low + (high - low) * s;
            (share(spline.domain_u(), u), share(spline.domain_v(), v))
        }
        Surface::Cone { radius, half_angle, .. } => (u, 1.0 - radius / half_angle.tan()),
        _ => (u, v),
    }
}

fn pushed(curve: &Wave, way: Vec3, near: &[Vec3]) -> Result<Surface, String> {
    let along = way.unit().ok_or("a surface pushed nowhere")?;
    match curve.shape() {
        Wave::Own(Curve::Line { origin, direction }) => {
            let normal = direction.cross(along);
            if normal.length() < SAME {
                return Err("a line pushed along itself makes no surface".into());
            }
            let frame = Frame::new(*origin, normal, *direction).ok_or("a plane without axes")?;
            return Ok(Surface::Plane { frame });
        }
        Wave::Own(Curve::Circle { frame, radius }) if frame.z.cross(along).length() < SAME => {
            return Ok(Surface::Cylinder { frame: *frame, radius: *radius });
        }
        _ => {}
    }
    let (first, last) = curve.range().ok_or("a surface pushed from a curve without end")?;
    let curve = curve.piece(first, last)?.to_spline();
    let reach = |points: &mut dyn Iterator<Item = f64>| {
        points.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| (low.min(at), high.max(at)))
    };
    let (least, most) = reach(&mut curve.points.iter().map(|p| p.dot(along)));
    let (low, high) = reach(&mut near.iter().map(|p| p.dot(along)));
    let (low, high) = (low - most, high - least);
    if !(low.is_finite() && high.is_finite() && low < high) {
        return Err("a face on a pushed curve has no border".into());
    }
    Ok(Surface::Spline(Arc::new(spline::extrusion(&curve, along, low, high))))
}

fn turned(curve: &Wave, axis: &Frame, turn: (f64, f64), near: &[Vec3]) -> Result<Surface, String> {
    let foot = |p: Vec3| axis.origin + axis.z * (p - axis.origin).dot(axis.z);
    match curve.shape() {
        Wave::Own(Curve::Line { origin, direction }) => {
            let (p, up) = (foot(*origin), direction.dot(axis.z));
            let out = *origin - p;
            let size = 1.0 + out.length();
            if direction.cross(axis.z).length() < SAME {
                let frame = Frame::new(p, axis.z, out).ok_or("a line turned around itself makes no surface")?;
                return Ok(Surface::Cylinder { frame, radius: out.length() });
            }
            if up.abs() < SAME {
                let frame = Frame::around(p, axis.z).ok_or("a plane without axes")?;
                return Ok(Surface::Plane { frame });
            }
            let side = *direction - axis.z * up;
            if out.cross(side).length() < SAME * size {
                // `out` can be nothing when the line begins on the axis
                let x = side.unit().ok_or("a cone without a width")?;
                let radius = out.dot(x);
                let slope = side.length() / up;
                let (x, radius, slope) = if radius < 0.0 { (-x, -radius, -slope) } else { (x, radius, slope) };
                let frame = Frame::new(p, axis.z, x).ok_or("a cone without axes")?;
                return Ok(Surface::Cone { frame, radius, half_angle: slope.atan() });
            }
        }
        Wave::Own(Curve::Circle { frame: ring, radius }) => {
            let (middle, size) = (foot(ring.origin), 1.0 + (ring.origin - axis.origin).length() + radius);
            let out = ring.origin - middle;
            let lies_flat = ring.z.dot(axis.z).abs() < SAME && out.dot(ring.z).abs() < SAME * size;
            if lies_flat && out.length() < SAME * size {
                let frame = Frame::new(middle, axis.z, ring.z.cross(axis.z)).ok_or("a sphere without axes")?;
                return Ok(Surface::Sphere { frame, radius: *radius });
            }
            if lies_flat && out.length() > *radius {
                let frame = Frame::new(middle, axis.z, out).ok_or("a torus without axes")?;
                return Ok(Surface::Torus { frame, major: out.length(), minor: *radius });
            }
        }
        _ => {}
    }
    let (first, last) = match (curve.shape(), curve.range()) {
        (_, Some(range)) => range,
        // A line that passes the axis at a distance: as long as the face is high
        (Wave::Own(Curve::Line { origin, direction }), None) => {
            let height = |p: &Vec3| (*p - *origin).dot(axis.z) / direction.dot(axis.z);
            let (low, high) =
                near.iter().map(height).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), t| (a.min(t), b.max(t)));
            if !(low < high) {
                return Err("a face on a turned line has no border".into());
            }
            (low, high)
        }
        _ => return Err("a surface turned from a curve without end".into()),
    };
    let curve = curve.piece(first, last)?.to_spline();
    let (from, to) = if turn.1 - turn.0 > TAU - 1e-9 { (turn.0, turn.0 + TAU) } else { turn };
    if !(from < to) {
        return Err("a surface turned by no angle".into());
    }
    Ok(Surface::Spline(Arc::new(SplineSurface::revolved(&curve, axis, from, to))))
}

/// The line or the circle that a function follows, from the first to the second parameter.
fn simple(at: &dyn Fn(f64) -> Option<Vec3>, from: f64, to: f64) -> Option<Segment> {
    const PLACES: usize = 24;
    let mut points = Vec::with_capacity(PLACES + 1);
    for i in 0..=PLACES {
        points.push(at(from + (to - from) * i as f64 / PLACES as f64)?);
    }
    let (a, b) = (points[0], points[PLACES]);
    let size = points.iter().map(|p| (*p - a).length()).fold(0.0, f64::max);
    let near = 4e-9 * (1.0 + size);
    if size < near {
        return None;
    }
    if let Some(direction) = (b - a).unit()
        && points.iter().all(|p| (*p - a).cross(direction).length() < near)
        && points.windows(2).all(|two| (two[1] - two[0]).dot(direction) > 0.0)
    {
        return Some(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() });
    }
    let circle = Curve::circle_through([a, points[PLACES / 3], points[2 * PLACES / 3]]).ok()?;
    let Curve::Circle { frame, radius } = &circle else { return None };
    if radius * 1e-12 > near
        || points.iter().any(|p| {
            let local = frame.local(*p);
            (local.x.hypot(local.y) - radius).abs() > near || local.z.abs() > near
        })
    {
        return None;
    }
    // Each step is less than half a turn
    let (start, mut end) = (circle.nearest(a), circle.nearest(a));
    for p in &points[1..] {
        let turn = (circle.nearest(*p) - end).rem_euclid(TAU);
        end += if turn > TAU / 2.0 { turn - TAU } else { turn };
    }
    let whole = ((end - start).abs() - TAU).abs() < 1e-9;
    let end = if whole { start + TAU.copysign(end - start) } else { end };
    ((end - start).abs() < TAU + 1e-9 && start != end).then_some(Segment { curve: circle, start, end })
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::Spline;

    fn line(origin: Vec3, direction: Vec3) -> Wave {
        Wave::Own(Curve::Line { origin, direction: direction.unit().unwrap() })
    }

    /// The surface has the points of the file, and the normal tells the side.
    fn fits(base: &Base, near: &[Vec3], kind: &str) {
        let (surface, against) = base.known(near, &[]).unwrap();
        assert!(format!("{surface:?}").starts_with(kind), "{surface:?}");
        let (low, high) = base.spread();
        for i in 1..10 {
            let s = f64::from(i) / 10.0;
            let on = base.at(low[0] + (high[0] - low[0]) * s, low[1] + (high[1] - low[1]) * (1.0 - s) * 0.9);
            let foot = surface.nearest(on.p);
            assert!(foot.distance.abs() < 1e-5, "{kind} {i}: {}", foot.distance);
            let normal = surface.normal(foot.u, foot.v).unwrap();
            assert_eq!(on.u.cross(on.v).dot(normal) < 0.0, against, "{kind} {i}");
        }
    }

    #[test]
    fn simple_surfaces_are_known() {
        let v = Vec3::new;
        let axis = Frame::around(v(1.0, 2.0, 3.0), v(0.2, 0.1, 1.0)).unwrap();
        let at = |x: f64, z: f64| axis.point(v(x, 0.0, z));
        let whole = (0.0, TAU);
        let turned = |curve: Wave| Base::Turned { curve, axis, turn: whole };
        let ring = |x: f64, radius: f64| {
            let frame = Frame { origin: at(x, 2.0), x: axis.x, y: axis.z, z: -axis.y };
            Wave::Own(Curve::Circle { frame, radius })
        };
        let half = Wave::Part(Box::new(ring(0.0, 3.0)), -TAU / 4.0, TAU / 4.0);
        for (base, kind) in [
            (turned(line(at(4.0, 0.0), axis.z)), "Cylinder"),
            (turned(line(at(4.0, 0.0), -axis.z)), "Cylinder"),
            (turned(line(at(4.0, 0.0), axis.z + axis.x * 0.5)), "Cone"),
            (turned(line(at(4.0, 0.0), axis.z - axis.x * 0.5)), "Cone"),
            (turned(line(at(4.0, 1.0), axis.x)), "Plane"),
            (turned(half), "Sphere"),
            (turned(ring(5.0, 3.0)), "Torus"),
            (Base::Pushed { curve: line(at(1.0, 1.0), axis.x), way: v(0.0, 3.0, 1.0) }, "Plane"),
            (Base::Pushed { curve: ring(5.0, 3.0), way: axis.y * -2.0 }, "Cylinder"),
        ] {
            fits(&base, &[], kind);
            // A mirror and a scale change nothing about that
            let mirror =
                Matrix { x: v(0.0, 2.0, 0.0), y: v(2.0, 0.0, 0.0), z: v(0.0, 0.0, 2.0), origin: v(1.0, 0.0, 0.0) };
            let moved = base.moved(&mirror).unwrap();
            fits(&moved, &[], kind);
            let (a, b) = (base.at(0.4, 0.3), moved.at(0.4, 0.3));
            assert!((mirror.point(a.p) - b.p).length() < 1e-12, "{kind}");
        }
    }

    /// A whole circle around a point of the axis has each point of its ball twice, with both sides; a line through the axis
    /// makes a cone on both sides of its tip.
    #[test]
    fn what_covers_itself_needs_its_places() {
        let axis = Frame::WORLD;
        let ring =
            Curve::Circle { frame: Frame { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::ZERO }, radius: 3.0 };
        for (curve, outer, inner) in [
            (Wave::Own(ring), [[0.0, -1.0], [3.0, 1.0]], [[0.0, 2.2], [3.0, 4.0]]),
            (line(Vec3::ZERO, Vec3::new(1.0, 0.0, 1.0)), [[0.0, 1.0], [6.0, 2.0]], [[0.0, -2.0], [6.0, -1.0]]),
        ] {
            let base = Base::Turned { curve, axis, turn: (0.0, TAU) };
            // Our cone goes on behind its tip like that of the file, so it has one side at each point
            match base.known(&[], &[]) {
                Err(what) => assert!(what.contains("two at each point"), "{what}"),
                Ok((surface, _)) => assert!(matches!(surface, Surface::Cone { .. }), "{surface:?}"),
            }
            for places in [outer, inner] {
                let (surface, against) = base.known(&[], &places).unwrap();
                let on = base.at(1.0, (places[0][1] + places[1][1]) / 2.0);
                let foot = surface.nearest(on.p);
                assert!(foot.distance.abs() < 1e-9);
                assert_eq!(on.u.cross(on.v).dot(surface.normal(foot.u, foot.v).unwrap()) < 0.0, against);
            }
        }
    }

    #[test]
    fn the_others_become_splines() {
        let v = Vec3::new;
        let arch = Spline::through(&[v(4.0, 0.0, 0.0), v(5.0, 0.0, 2.0), v(4.0, 0.0, 5.0)], None, None).unwrap();
        let arch = Wave::Own(Curve::Spline(Arc::new(arch)));
        fits(&Base::Turned { curve: arch.clone(), axis: Frame::WORLD, turn: (0.0, TAU) }, &[], "Spline");
        fits(&Base::Turned { curve: arch.clone(), axis: Frame::WORLD, turn: (0.5, 2.0) }, &[], "Spline");
        let near = [v(4.0, -1.0, 0.0), v(4.0, 9.0, 0.0)];
        fits(&Base::Pushed { curve: arch.clone(), way: v(0.0, 1.0, 0.0) }, &near, "Spline");
        let other = arch.moved(&Matrix { origin: v(1.0, 6.0, 0.0), ..Matrix::IDENTITY }).unwrap();
        let (low, high) = arch.range().unwrap();
        let ruled = Base::Ruled { curves: Box::new([(arch, low, high), (other, low, high)]) };
        fits(&ruled, &[], "Spline");
        let ball = Base::Own(Surface::Sphere { frame: Frame::WORLD, radius: 5.0 });
        let beside = Base::Beside(Box::new(ball), -2.0);
        let (surface, _) = beside.known(&[], &[]).unwrap();
        assert_eq!(surface, Surface::Sphere { frame: Frame::WORLD, radius: 3.0 });
    }

    #[test]
    fn a_path_on_a_cylinder_becomes_a_circle_a_line_or_a_spline() {
        let base = Base::Own(Surface::Cylinder { frame: Frame::WORLD, radius: 2.0 });
        let kind = |direction: Vec3| {
            let curve = base.curve(&line(Vec3::new(0.3, 1.0, 0.0), direction), 0.0, 2.0).unwrap();
            for (t, end) in [(0.0, curve.start_point()), (2.0, curve.end_point())] {
                let at = Vec3::new(0.3, 1.0, 0.0) + direction.unit().unwrap() * t;
                assert!((base.at(at.x, at.y).p - end).length() < 1e-9);
            }
            match curve.curve {
                Curve::Line { .. } => "line",
                Curve::Circle { .. } => "circle",
                _ => "other",
            }
        };
        assert_eq!([Vec3::X, -Vec3::Y, Vec3::X + Vec3::Y].map(kind), ["circle", "line", "other"]);
    }
}
