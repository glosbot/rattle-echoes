// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the surfaces of a body meet when they go on beyond their faces.

use geom::crossing::{Area, Borders, Touch, curve_and_surface, surfaces};
use geom::{Curve, Segment, SplineSurface, Surface};
use num::{Vec3, solve};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// A corner may lie this far beside its edges and faces, in millimetres: what a body allows for its own points.
pub(crate) const CLOSE: f64 = 2e-6;
/// Lines that are no exact curves lie this close to the true ones, in millimetres.
const EXACT: f64 = 2e-7;
/// A spline surface goes on by this share of its length behind each of its ends.
const FURTHER: f64 = 0.3;

/// The space in which surfaces are followed: a ball around the body.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Room {
    middle: Vec3,
    far: f64,
}

/// A line on which two surfaces cross or touch.
struct Line {
    segment: Segment,
    closed: bool,
}

impl Room {
    /// Ten times as wide as the points: extended faces may meet far outside.
    pub fn around(points: &[Vec3]) -> Room {
        let least = |a: Vec3, b: &Vec3| Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
        let most = |a: Vec3, b: &Vec3| Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z));
        let first = points.first().copied().unwrap_or(Vec3::ZERO);
        let (low, high) = (points.iter().fold(first, least), points.iter().fold(first, most));
        Room { middle: (low + high) * 0.5, far: 5.0 * (high - low).length().max(1e-3) }
    }

    /// The same with more space, for a change that leads this far away.
    pub fn wider(self, by: f64) -> Room {
        Room { far: self.far + 5.0 * by.abs(), ..self }
    }

    /// The surface as far as the room goes.
    fn window(&self, surface: &Surface) -> Area {
        let window = match surface {
            Surface::Plane { frame } => {
                let at = frame.local(self.middle);
                [at.x - self.far, at.x + self.far, at.y - self.far, at.y + self.far]
            }
            Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => {
                let at = frame.local(self.middle).z;
                [-PI, PI, at - self.far, at + self.far]
            }
            _ => return Area::whole(surface.clone()),
        };
        Area { surface: surface.clone(), borders: Borders::Window(window) }
    }

    /// All lines that two surfaces have in common, spline surfaces with what goes on behind their ends.
    fn lines(&self, a: &Surface, b: &Surface) -> Vec<Line> {
        let (a, b) = (extended(a), extended(b));
        let whole = surfaces(&Area::whole(a.clone()), &Area::whole(b.clone()), EXACT);
        let Ok(found) = whole.or_else(|_| surfaces(&self.window(&a), &self.window(&b), EXACT)) else {
            return Vec::new();
        };
        let mut result: Vec<Line> = Vec::new();
        let crossing = found.lines.into_iter().map(|line| (line.segment, line.closed));
        let touching = found.touches.into_iter().filter_map(|touch| match touch {
            Touch::Curve { segment, closed, .. } => Some((segment, closed)),
            _ => None,
        });
        for (mut segment, closed) in crossing.chain(touching) {
            // Of an exact curve that is cut where it touches something, all belongs to both surfaces
            match &segment.curve {
                Curve::Line { .. } => {
                    let at = segment.curve.nearest(self.middle);
                    (segment.start, segment.end) = (at - 4.0 * self.far, at + 4.0 * self.far);
                }
                Curve::Circle { .. } | Curve::Ellipse { .. } => (segment.start, segment.end) = (0.0, TAU),
                Curve::Spline(_) => {}
            }
            let closed = closed || segment.curve.period().is_some();
            if !result.iter().any(|line| line.segment == segment) {
                result.push(Line { segment, closed });
            }
        }
        result
    }

    /// The ways along two surfaces from one place to another, the one that passes `near` first. A way is one piece, or
    /// several where a closed spline begins. With `closed` they lead around, back to where they began.
    pub fn ways(&self, a: &Surface, b: &Surface, from: Vec3, to: Vec3, closed: bool, near: Vec3) -> Vec<Vec<Segment>> {
        let mut result: Vec<(f64, Vec<Segment>)> = Vec::new();
        for line in self.lines(a, b) {
            let Line { segment, closed: around } = line;
            let curve = &segment.curve;
            let on = |p: Vec3| Some(segment.nearest(p)).filter(|t| (curve.point(*t) - p).length() <= 5.0 * CLOSE);
            let piece = |start: f64, end: f64| Segment { curve: curve.clone(), start, end };
            let mut add = |way: Vec<Segment>| {
                let way: Vec<Segment> = way.into_iter().filter(|part| part.length() > CLOSE).collect();
                let beside = |part: &Segment| (part.curve.point(part.nearest(near)) - near).length();
                let gap = way.iter().map(beside).fold(f64::INFINITY, f64::min);
                if !way.is_empty() {
                    result.push((gap, way));
                }
            };
            if closed {
                match (curve.period(), on(from)) {
                    (Some(period), Some(start)) => add(vec![piece(start, start + period)]),
                    _ if around => add(vec![segment.clone()]),
                    _ => {}
                }
                continue;
            }
            let (Some(s), Some(t)) = (on(from), on(to)) else { continue };
            match curve.period() {
                Some(period) => {
                    let up = (t - s).rem_euclid(period);
                    add(vec![piece(s, s + up)]);
                    add(vec![piece(s, s + up - period)]);
                }
                None => {
                    add(vec![piece(s, t)]);
                    if around {
                        let (first, last) = (segment.start, segment.end);
                        let ends = if (s < t) == (first < last) { [first, last] } else { [last, first] };
                        add(vec![piece(s, ends[0]), piece(ends[1], t)]);
                    }
                }
            }
        }
        result.sort_by(|a, b| a.0.total_cmp(&b.0));
        result.into_iter().map(|(_, way)| way).collect()
    }

    /// The places that lie on all these surfaces, the one next to `near` first. Of two surfaces it is the place next to
    /// `near` on the line that they share.
    pub fn corners(&self, surfaces: &[&Surface], near: Vec3) -> Vec<Vec3> {
        let mut own: Vec<&Surface> = Vec::new();
        for surface in surfaces {
            if !own.iter().any(|other| other.same(surface).is_some()) {
                own.push(surface);
            }
        }
        let effort = |surface: &Surface| match surface {
            Surface::Plane { .. } => 0,
            Surface::Spline(_) => 5,
            _ => 2,
        };
        own.sort_by_key(|surface| effort(surface));
        let mut result: Vec<Vec3> = Vec::new();
        for i in 0..own.len() {
            for j in i + 1..own.len() {
                for line in self.lines(own[i], own[j]) {
                    let others: Vec<&Surface> = (0..own.len()).filter(|k| *k != i && *k != j).map(|k| own[k]).collect();
                    let Some(first) = others.first() else {
                        result.push(line.segment.curve.point(line.segment.nearest(near)));
                        continue;
                    };
                    let Ok(found) = curve_and_surface(&line.segment, &self.window(&extended(first))) else { continue };
                    let ends = found.along.iter().flat_map(|(from, to)| [*from, *to]);
                    let ends = ends.map(|t| line.segment.curve.point(t));
                    for p in found.places.iter().map(|hit| hit.point).chain(ends) {
                        let p = polished(&own, p);
                        let on = |surface: &&Surface| extended(surface).nearest(p).distance.abs() <= CLOSE;
                        if own.iter().all(on) && !result.iter().any(|q| (*q - p).length() <= CLOSE) {
                            result.push(p);
                        }
                    }
                }
                if !result.is_empty() {
                    result.sort_by(|a, b| (*a - near).length().total_cmp(&(*b - near).length()));
                    return result;
                }
            }
        }
        result
    }
}

/// The place on three surfaces that stand well across each other, next to a point that is nearly there.
fn polished(surfaces: &[&Surface], mut p: Vec3) -> Vec3 {
    let start = p;
    let foot = |surface: &Surface, p: Vec3| {
        let foot = surface.nearest(p);
        surface.normal(foot.u, foot.v).map(|n| ([n.x, n.y, n.z], foot.distance))
    };
    let mut best: Option<(f64, [&Surface; 3])> = None;
    for (i, a) in surfaces.iter().enumerate() {
        for (j, b) in surfaces.iter().enumerate().skip(i + 1) {
            for c in surfaces.iter().skip(j + 1) {
                let [Some(x), Some(y), Some(z)] = [a, b, c].map(|surface| foot(surface, p)) else { return p };
                let [x, y, z] = [x.0, y.0, z.0].map(|n| Vec3::new(n[0], n[1], n[2]));
                let size = x.dot(y.cross(z)).abs();
                if size > 0.01 && best.is_none_or(|(most, _)| size > most) {
                    best = Some((size, [a, b, c]));
                }
            }
        }
    }
    let Some((_, own)) = best else { return p };
    for _ in 0..4 {
        let [Some(a), Some(b), Some(c)] = own.map(|surface| foot(surface, p)) else { return start };
        let Some([x, y, z]) = solve([a.0, b.0, c.0], [a.1, b.1, c.1]) else { return start };
        p = p - Vec3::new(x, y, z);
    }
    if (p - start).length() <= 1e-3 { p } else { start }
}

/// A spline surface that goes on behind its ends as its last pieces do; every other surface as it is.
pub(crate) fn extended(surface: &Surface) -> Surface {
    let Surface::Spline(spline) = surface else { return surface.clone() };
    let mut own = spline.as_ref().clone();
    if !own.is_closed_u() {
        own = longer(&longer(&own).reversed_u()).reversed_u();
    }
    if !own.is_closed_v() {
        own = longer(&longer(&own.swapped()).reversed_u()).reversed_u().swapped();
    }
    Surface::Spline(Arc::new(own))
}

/// The surface with its last piece along u continued.
fn longer(spline: &SplineSurface) -> SplineSurface {
    let (first, last) = spline.domain_u();
    let Some(before) = spline.knots_u.iter().copied().filter(|knot| *knot < last).reduce(f64::max) else {
        return spline.clone();
    };
    let further = (last - first) * FURTHER;
    let tail = spline.piece((before, last), spline.domain_v());
    let (degree, count_v) = (tail.degree_u, tail.count_v());
    // De Casteljau's steps lead to a place behind the end as well as to one before it
    let share = 1.0 + further / (last - before);
    let weight = |i: usize| tail.weights.get(i).copied().unwrap_or(1.0);
    let mut net: Vec<(Vec3, f64)> = (0..tail.points.len()).map(|i| (tail.points[i] * weight(i), weight(i))).collect();
    for step in 1..=degree {
        for i in (step..=degree).rev() {
            for j in 0..count_v {
                let (a, b) = (net[(i - 1) * count_v + j], net[i * count_v + j]);
                net[i * count_v + j] = (a.0 * (1.0 - share) + b.0 * share, a.1 * (1.0 - share) + b.1 * share);
            }
        }
    }
    if net.iter().any(|(_, weight)| *weight <= 1e-6) {
        return spline.clone();
    }
    let weights = |net: &[(Vec3, f64)]| net.iter().map(|(_, weight)| *weight).collect::<Vec<f64>>();
    let mut own = if before > first { spline.piece((first, before), spline.domain_v()) } else { tail.clone() };
    let mut points = Vec::new();
    let mut heavy = Vec::new();
    if before > first {
        points.append(&mut own.points);
        heavy = if own.weights.is_empty() { vec![1.0; points.len()] } else { own.weights.clone() };
        // Both pieces have the row between them
        points.truncate(points.len() - count_v);
        heavy.truncate(points.len());
        own.knots_u.truncate(own.knots_u.len() - 1);
        own.knots_u.extend(vec![last + further; degree + 1]);
    } else {
        own.knots_u = [vec![first; degree + 1], vec![last + further; degree + 1]].concat();
    }
    points.extend(net.iter().map(|(p, weight)| *p / *weight));
    heavy.extend(weights(&net));
    let weights = if spline.weights.is_empty() { Vec::new() } else { heavy };
    SplineSurface { points, weights, ..own }
}
