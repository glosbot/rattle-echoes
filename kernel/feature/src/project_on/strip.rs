// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Along a direction or on rays from a point: what the curve sweeps out on its way crosses the faces.

use super::ONE;
use body::measure::Tree;
use body::{Body, Look, Piece, Trimmed};
use geom::crossing::{Area, Borders, curve_and_surface};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// Below this sine a direction runs along another one: 1e-7 mm on 100 mm.
const ALONG: f64 = 1e-9;
/// The strip goes this far beyond the body, in millimetres.
const BEYOND: f64 = 1.0;
/// So many places of a flat curve are looked at to find how far it reaches to both sides.
const LOOKS: usize = 256;

/// What a curve sweeps out.
enum Strip {
    /// A surface. Every plane shows the curve as itself or as an oval, not as a line.
    Sheet(Area),
    /// Pieces of the plane in which both the curve and the rays lie.
    Flat(Vec<Area>),
    /// The curve runs along the rays: only a line.
    Ray(Segment),
}

pub fn thrown(trimmed: &Trimmed, body: &Body, curve: &Segment, look: Look) -> Result<(Vec<Piece>, Vec<Vec3>)> {
    let corners = corners(trimmed.reach());
    if body.mesh.triangles.is_empty() || trimmed.numbers().next().is_none() {
        return Ok((Vec::new(), Vec::new()));
    }
    let strip = match look {
        Look::Along(way) => {
            let way = way.unit().ok_or_else(|| Error::argument("the direction of a projection has no length"))?;
            along(curve, way, &corners)?
        }
        Look::From(eye) => {
            let near = Tree::new(&body.mesh)?.nearest(eye).distance;
            if !(near > ONE) {
                return Err(Error::refused("a curve cannot be thrown from a point that lies on the body"));
            }
            from(curve, eye, near, &corners)?
        }
    };
    let (areas, spreads) = match strip {
        Strip::Sheet(area) => (vec![area], true),
        Strip::Flat(areas) => (areas, false),
        Strip::Ray(ray) => return Ok((Vec::new(), hits(trimmed, &ray)?)),
    };
    let (mut pieces, mut points) = (Vec::new(), Vec::new());
    for face in trimmed.numbers() {
        // On a plane the curve is known without a search
        if let (Surface::Plane { frame }, true) = (trimmed.surface(face), spreads)
            && let Ok(flat) = look.throw(frame, curve)
        {
            let put = Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
            for own in flat {
                let own = own.moved(&put).ok_or_else(|| Error::broken("a plane without a frame"))?;
                let parts = trimmed.on_face(face, &own)?;
                pieces.extend(parts.into_iter().map(|curve| Piece { curve, faces: vec![face], others: Vec::new() }));
            }
            continue;
        }
        for area in &areas {
            let (own, more) = trimmed.crossed_on(face, area)?;
            pieces.extend(own);
            points.extend(more);
        }
    }
    Ok((pieces, points))
}

/// Where a ray goes through the faces.
fn hits(trimmed: &Trimmed, ray: &Segment) -> Result<Vec<Vec3>> {
    let mut points = Vec::new();
    for face in trimmed.numbers() {
        let found = curve_and_surface(ray, trimmed.area(face)).map_err(Error::refused)?;
        points.extend(found.places.iter().map(|hit| hit.point));
    }
    Ok(points)
}

fn corners([low, high]: [Vec3; 2]) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        let pick = |bit: usize, low: f64, high: f64| if i >> bit & 1 == 0 { low } else { high };
        Vec3::new(pick(0, low.x, high.x), pick(1, low.y, high.y), pick(2, low.z, high.z))
    })
}

fn range(values: impl Iterator<Item = f64>) -> [f64; 2] {
    values.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], x| [low.min(x), high.max(x)])
}

fn part(curve: &Segment, i: usize) -> Vec3 {
    curve.curve.point(curve.start + (curve.end - curve.start) * i as f64 / LOOKS as f64)
}

/// The strip along a direction of length 1, long enough for the whole body.
fn along(curve: &Segment, way: Vec3, corners: &[Vec3; 8]) -> Result<Strip> {
    let spline = curve.to_spline();
    let start = curve.start_point();
    let [low, high] = range(corners.iter().map(|&p| (p - start).dot(way)));
    let [least, most] = range(spline.points.iter().map(|&p| (p - start).dot(way)));
    let (first, last) = (low - most - BEYOND, high - least + BEYOND);
    // Is the curve flat, and the direction in its plane?
    let aside = |p: Vec3| (p - start) - way * (p - start).dot(way);
    let widest =
        spline.points.iter().map(|&p| aside(p)).fold(Vec3::ZERO, |a, b| if b.length() > a.length() { b } else { a });
    if widest.length() <= ONE {
        let line = Curve::Line { origin: start, direction: way };
        return Ok(Strip::Ray(Segment { curve: line, start: low - BEYOND, end: high + BEYOND }));
    }
    let frame = Frame::new(start, widest.cross(way), widest).ok_or_else(|| Error::broken("a strip without a width"))?;
    if spline.points.iter().all(|&p| (p - start).dot(frame.z).abs() <= ONE / 10.0) {
        let [left, right] = extremes(curve, &|p| (p - start).dot(frame.x));
        let sign = way.dot(frame.y).signum();
        let [bottom, top] = range([low - BEYOND, high + BEYOND].into_iter().map(|h| h * sign));
        let borders = Borders::Window([left, right, bottom, top]);
        return Ok(Strip::Flat(vec![Area { surface: Surface::Plane { frame }, borders }]));
    }
    if let Curve::Circle { frame, radius } = &curve.curve
        && frame.z.cross(way).length() <= ALONG
    {
        let sign = frame.z.dot(way).signum();
        let [bottom, top] = range([first, last].into_iter().map(|h| h * sign));
        let borders = Borders::Window(window(curve, [bottom, top]));
        return Ok(Strip::Sheet(Area { surface: Surface::Cylinder { frame: *frame, radius: *radius }, borders }));
    }
    let shifted = Spline { points: spline.points.iter().map(|&p| p + way * first).collect(), ..spline };
    let surface = Surface::Spline(Arc::new(SplineSurface::extruded(&shifted, way * (last - first))));
    Ok(Strip::Sheet(Area::whole(surface)))
}

/// The angles of an arc and two heights.
fn window(curve: &Segment, [bottom, top]: [f64; 2]) -> [f64; 4] {
    let (from, to) = (curve.start.min(curve.end), curve.start.max(curve.end));
    if to - from >= TAU * (1.0 - 1e-12) { [-PI, PI, bottom, top] } else { [from, to, bottom, top] }
}

/// The smallest and the largest value along a curve.
fn extremes(curve: &Segment, value: &dyn Fn(Vec3) -> f64) -> [f64; 2] {
    let at = |s: f64| value(curve.curve.point(curve.start + (curve.end - curve.start) * s));
    let best = |sign: f64| {
        let better = |a: &usize, b: &usize| {
            (sign * at(*a as f64 / LOOKS as f64)).total_cmp(&(sign * at(*b as f64 / LOOKS as f64)))
        };
        let near = (0..=LOOKS).max_by(better).unwrap_or(0) as f64;
        // The golden section between its neighbours
        let (mut a, mut b) = ((near - 1.0).max(0.0) / LOOKS as f64, (near + 1.0).min(LOOKS as f64) / LOOKS as f64);
        let golden = (5f64.sqrt() - 1.0) / 2.0;
        for _ in 0..60 {
            let (c, d) = (b - (b - a) * golden, a + (b - a) * golden);
            if sign * at(c) > sign * at(d) { b = d } else { a = c }
        }
        [at(0.0), at(1.0), at((a + b) / 2.0)]
            .into_iter()
            .fold(-sign * f64::INFINITY, |x, y| if sign * y > sign * x { y } else { x })
    };
    [best(-1.0), best(1.0)]
}

/// From which angle to which a flat curve goes around a point, at most once around.
fn turned(curve: &Segment, angle: &dyn Fn(Vec3) -> f64) -> Result<[f64; 2]> {
    // The angle nearest to another one
    let beside = |p: Vec3, old: f64| {
        let step = angle(p) - old;
        old + step - TAU * (step / TAU).round()
    };
    let mut angles = vec![angle(part(curve, 0))];
    for i in 1..=LOOKS {
        let old = angles[i - 1];
        let new = beside(part(curve, i), old);
        if (new - old).abs() > PI / 2.0 {
            return Err(Error::missing("throwing a flat curve from a point close beside it", "feature"));
        }
        angles.push(new);
    }
    let best = |sign: f64| {
        let near = (0..=LOOKS).max_by(|&a, &b| (sign * angles[a]).total_cmp(&(sign * angles[b]))).unwrap_or(0);
        let at = |i: usize| curve.start + (curve.end - curve.start) * i as f64 / LOOKS as f64;
        let own =
            Segment { curve: curve.curve.clone(), start: at(near.saturating_sub(1)), end: at((near + 1).min(LOOKS)) };
        extremes(&own, &|p| beside(p, angles[near]))
    };
    let (low, high) = (best(-1.0)[0], best(1.0)[1]);
    Ok([low, high.min(low + TAU)])
}

/// The part of a plane between two angles, from one distance to at least another one, in wedges of at most a quarter.
fn wedges(frame: &Frame, [low, high]: [f64; 2], [near, far]: [f64; 2]) -> Vec<Area> {
    let count = ((high - low) / (PI / 2.0)).ceil().max(1.0);
    let step = (high - low) / count;
    // The far side is a line beyond the body
    let out = far / (step / 2.0).cos();
    let wedge = |i: usize| {
        let (low, high) = (low + step * i as f64, low + step * (i + 1) as f64);
        let at = |angle: f64, out: f64| frame.origin + (frame.x * angle.cos() + frame.y * angle.sin()) * out;
        let ring = [at(low, near), at(low, out), at(high, out), at(high, near)];
        let side = |i: usize| {
            let (a, b) = (ring[i], ring[(i + 1) % 4]);
            let length = (b - a).length();
            Segment { curve: Curve::Line { origin: a, direction: (b - a) / length }, start: 0.0, end: length }
        };
        Area { surface: Surface::Plane { frame: *frame }, borders: Borders::Loops(vec![(0..4).map(side).collect()]) }
    };
    (0..count as usize).map(wedge).collect()
}

/// The strip on the rays from a point. It begins before the nearest place of the body, `near` away.
fn from(curve: &Segment, eye: Vec3, near: f64, corners: &[Vec3; 8]) -> Result<Strip> {
    let spline = curve.to_spline();
    let [least, most] = range((0..=LOOKS).map(|i| (part(curve, i) - eye).length()));
    if !(least > ONE) {
        return Err(Error::refused("a curve cannot be thrown from a point that lies on it"));
    }
    let far = corners.iter().map(|&p| (p - eye).length()).fold(0.0, f64::max) + BEYOND;
    let start = curve.start_point() - eye;
    let ray = start / start.length();
    let widest = spline.points.iter().map(|&p| (p - eye) - ray * (p - eye).dot(ray));
    let widest = widest.fold(Vec3::ZERO, |a, b| if b.length() > a.length() { b } else { a });
    if widest.length() <= ONE {
        let line = Curve::Line { origin: eye, direction: ray };
        return Ok(Strip::Ray(Segment { curve: line, start: near / 2.0, end: far }));
    }
    let frame = Frame::new(eye, ray.cross(widest), ray).ok_or_else(|| Error::broken("a strip without a width"))?;
    if spline.points.iter().all(|&p| (p - eye).dot(frame.z).abs() <= ONE / 10.0) {
        let turned = turned(curve, &|p| (p - eye).dot(frame.y).atan2((p - eye).dot(frame.x)))?;
        return Ok(Strip::Flat(wedges(&frame, turned, [near / 2.0, far])));
    }
    let (small, large) = (near / 2.0 / most, far / least);
    if let Curve::Circle { frame, radius } = &curve.curve {
        let local = frame.local(eye);
        if local.x.hypot(local.y) <= ALONG * local.z.abs() {
            // The eye is the tip
            let half_angle = (radius / -local.z).atan();
            let height = |share: f64| local.z * (1.0 - share);
            let [bottom, top] = range([height(small), height(large)].into_iter());
            let borders = Borders::Window(window(curve, [bottom, top]));
            let surface = Surface::Cone { frame: *frame, radius: *radius, half_angle };
            return Ok(Strip::Sheet(Area { surface, borders }));
        }
    }
    let scaled = |share: f64| Spline {
        points: spline.points.iter().map(|&p| eye + (p - eye) * share).collect(),
        ..spline.clone()
    };
    let sheet = SplineSurface::through(&[scaled(small), scaled(large)], true, None, None).map_err(Error::refused)?;
    Ok(Strip::Sheet(Area::whole(Surface::Spline(Arc::new(sheet)))))
}
