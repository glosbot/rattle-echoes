// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One face of a skin: a plane, cylinder or cone where it fits exactly, otherwise a spline surface. `bands` puts them
//! together.

use super::matching::{Joint, Stop, Track};
use super::ring::SMOOTH;
use geom::{Curve, DISTANCE, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Two of the four lofted rings (see `skin`) have the places that follow from this number of chords, right to 1.2e-6 of
/// the whole; with 13 or 15 they are 15 to 40 times farther away. On a third one it is 8e-5.
const CHORDS: usize = 14;

/// One face of a skin. u runs along the outline and v from the first section of its band to the last one, both from 0
/// to 1.
pub(crate) struct Face {
    pub surface: Surface,
    /// The places along the outline where its facets begin and end.
    pub cuts: Vec<f64>,
    /// The same along v, as far as this face needs them.
    pub levels: Vec<f64>,
    pub joint: Joint,
    /// The first strip on it.
    pub strip: usize,
    /// It is a point in both sections beside it.
    pub is_empty: bool,
    pub shape: Shape,
}

pub(crate) enum Shape {
    /// Lines between the corners: two in the first section, two in the last one.
    Flat([[Vec3; 2]; 2]),
    /// Around an axis, with two middles and two radii. `cuts` are angles here.
    Round {
        frame: Frame,
        middles: [Vec3; 2],
        radii: [f64; 2],
    },
    Spline(Arc<SplineSurface>),
    /// Straight between the curves of two sections at the same u.
    Between([End; 2]),
}

/// The curve of one section, or the point to which the strip shrinks there.
#[derive(Clone)]
pub(crate) enum End {
    Point(Vec3),
    Curve(Arc<Spline>),
}

impl End {
    pub fn point(&self, u: f64) -> Vec3 {
        match self {
            End::Point(point) => *point,
            End::Curve(curve) => curve.point(u),
        }
    }
}

impl Face {
    pub fn point(&self, u: f64, v: f64) -> Vec3 {
        let between = |a: Vec3, b: Vec3, t: f64| if t == 1.0 { b } else { a + (b - a) * t };
        match &self.shape {
            Shape::Flat([[a, b], [c, d]]) => between(between(*a, *b, u), between(*c, *d, u), v),
            Shape::Round { frame, middles, radii } => {
                let (sin, cos) = u.sin_cos();
                let radius = radii[0] + (radii[1] - radii[0]) * v;
                between(middles[0], middles[1], v) + (frame.x * cos + frame.y * sin) * radius
            }
            Shape::Spline(spline) => spline.point(u, v),
            Shape::Between([one, two]) => between(one.point(u), two.point(u), v),
        }
    }

    /// The place along the outline that is nearest to a point, at the first section (0) or at the last one (1).
    pub fn u_at(&self, point: Vec3, v: f64) -> f64 {
        match &self.shape {
            Shape::Flat(lines) => {
                let [a, b] = lines[if v == 0.0 { 0 } else { 1 }];
                let way = b - a;
                if way.dot(way) > 0.0 { ((point - a).dot(way) / way.dot(way)).clamp(0.0, 1.0) } else { 0.0 }
            }
            Shape::Round { frame, middles, .. } => {
                let out = point - middles[if v == 0.0 { 0 } else { 1 }];
                let angle = out.dot(frame.y).atan2(out.dot(frame.x));
                let (one, two) = (self.cuts[0], self.cuts[self.cuts.len() - 1]);
                let (low, high) = (one.min(two), one.max(two));
                let place = low + (angle - low).rem_euclid(TAU);
                if place <= high {
                    place
                } else if place - high < low + TAU - place {
                    high
                } else {
                    low
                }
            }
            Shape::Spline(spline) => spline.line_at_v(v).nearest(point),
            Shape::Between(ends) => match &ends[if v == 0.0 { 0 } else { 1 }] {
                End::Point(_) => 0.0,
                End::Curve(curve) => curve.nearest(point),
            },
        }
    }

    /// Its border at the first or the last section. None at a point.
    pub fn rim(&self, v: f64) -> Option<Segment> {
        let (first, last) = (self.cuts[0], self.cuts[self.cuts.len() - 1]);
        let curve = match &self.shape {
            Shape::Flat(_) => {
                let (from, to) = (self.point(0.0, v), self.point(1.0, v));
                return line(from, to);
            }
            Shape::Round { frame, middles, radii } => {
                let end = if v == 0.0 { 0 } else { 1 };
                if radii[end] <= 1e-9 {
                    return None;
                }
                let curve = Curve::Circle { frame: Frame { origin: middles[end], ..*frame }, radius: radii[end] };
                return Some(Segment { curve, start: first, end: last });
            }
            Shape::Spline(spline) => Arc::new(spline.line_at_v(v)),
            Shape::Between(ends) => match &ends[if v == 0.0 { 0 } else { 1 }] {
                End::Point(_) => return None,
                End::Curve(curve) => curve.clone(),
            },
        };
        if curve.points.iter().all(|point| (*point - curve.points[0]).length() <= 1e-9) {
            return None;
        }
        if curve.points.len() == 2 {
            return line(curve.points[0], curve.points[1]);
        }
        Some(Segment { curve: Curve::Spline(curve), start: 0.0, end: 1.0 })
    }

    /// Its border along v at the start, u of the first cut.
    pub fn start(&self) -> Option<Segment> {
        match &self.shape {
            Shape::Spline(spline) if spline.degree_v > 1 => {
                Some(Segment { curve: Curve::Spline(Arc::new(spline.line_at_u(0.0))), start: 0.0, end: 1.0 })
            }
            _ => line(self.point(self.cuts[0], 0.0), self.point(self.cuts[0], 1.0)),
        }
    }

    /// Do two faces that share a point have one tangent plane there?
    pub fn goes_on(&self, other: &Face, point: Vec3) -> bool {
        let normal = |face: &Face| {
            let foot = face.surface.nearest(point);
            face.surface.normal(foot.u, foot.v)
        };
        match (normal(self), normal(other)) {
            (Some(one), Some(two)) => one.cross(two).length() < SMOOTH.sin(),
            _ => false,
        }
    }
}

fn line(from: Vec3, to: Vec3) -> Option<Segment> {
    let direction = (to - from).unit()?;
    Some(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() })
}

/// The plane, cylinder or cone between two sections, when their curves lie on one.
pub(super) fn simple(track: &Track, sections: [usize; 2], strip: usize) -> Option<Shape> {
    let line = |section: usize| [track.at(section, strip, 0.0).0, track.at(section, strip, 1.0).0];
    let curve = |section: usize| match &track.stops[section] {
        Stop::Ring(ring) if !track.is_shut(section, strip) => {
            let (from, to) = track.strips[strip].ends[section];
            ring.stretch(from, to).map(|segment| (segment, ring.place))
        }
        _ => None,
    };
    let curves = sections.map(curve);
    let is_point = |end: usize| track.is_shut(sections[end], strip);
    let is_line =
        |end: usize| is_point(end) || matches!(&curves[end], Some((Segment { curve: Curve::Line { .. }, .. }, _)));
    if is_line(0) && is_line(1) {
        let corners = sections.map(line);
        return holds(&plane(&corners)?, corners.as_flattened()).then_some(Shape::Flat(corners));
    }
    let circle = |end: usize| match &curves[end] {
        Some((Segment { curve: Curve::Circle { frame, radius }, start, end }, place)) => {
            let origin = place.point(frame.origin);
            let axes = Frame { origin, x: place.vector(frame.x), y: place.vector(frame.y), z: place.vector(frame.z) };
            Some((axes, *radius, *start, *end))
        }
        _ => None,
    };
    let circles = [circle(0), circle(1)];
    let (frame, ..) = circles[0].or(circles[1])?;
    if (0..2).any(|end| circles[end].is_none() && !is_point(end)) {
        return None;
    }
    let middle = |end: usize| circles[end].map_or(track.at(sections[end], strip, 0.0).0, |circle| circle.0.origin);
    let middles = [middle(0), middle(1)];
    let way = middles[1] - middles[0];
    let size = way.length();
    if size == 0.0 || way.cross(frame.z).length() > 1e-9 {
        return None;
    }
    let radii = [circles[0].map_or(0.0, |circle| circle.1), circles[1].map_or(0.0, |circle| circle.1)];
    if let [Some((one, _, start, end)), Some((two, _, from, to))] = circles {
        let whole = |start: f64, end: f64| ((end - start).abs() - TAU).abs() < 1e-9;
        let reach = radii[0].max(radii[1]);
        if one.z.cross(two.z).length() * reach > 1e-9 || whole(start, end) != whole(from, to) {
            return None;
        }
        let same = (0..2).all(|end| {
            let out = |one: usize| (line(sections[one])[end] - middles[one]) / radii[one];
            (out(0) - out(1)).length() * reach < 1e-9
        });
        let turn = |start: f64, end: f64, frame: &Frame| (end - start) * frame.z.dot(one.z).signum();
        if whole(start, end) && track.is_joined && !same {
            return None;
        }
        if !whole(start, end) && !(same && (turn(start, end, &one) - turn(from, to, &two)).abs() < 1e-6) {
            return None;
        }
    }
    Some(Shape::Round { frame: if radii[1] > radii[0] { circles[1]?.0 } else { frame }, middles, radii })
}

fn plane(corners: &[[Vec3; 2]; 2]) -> Option<Frame> {
    let [[a, b], [c, d]] = *corners;
    let (one, two) = ((b - a).cross(c - a), (c - d).cross(b - d));
    let normal = if one.length() >= two.length() { one } else { two };
    let along = if (b - a).length() >= (d - c).length() { b - a } else { d - c };
    Frame::new(a, normal, along)
}

pub(super) fn simple_surface(
    shape: &Shape,
    track: &Track,
    sections: [usize; 2],
    strip: usize,
) -> Result<(Surface, Vec<f64>)> {
    match shape {
        Shape::Flat(corners) => {
            let frame = plane(corners).ok_or_else(|| Error::broken("a flat side has no direction"))?;
            Ok((Surface::Plane { frame }, vec![0.0, 1.0]))
        }
        Shape::Round { frame, middles, radii } => {
            let wide = if radii[1] > radii[0] { 1 } else { 0 };
            let Stop::Ring(ring) = &track.stops[sections[wide]] else {
                return Err(Error::broken("a round side without a radius"));
            };
            let (from, to) = track.strips[strip].ends[sections[wide]];
            let piece = ring.stretch(from, to).ok_or_else(|| Error::broken("a round side without its circle"))?;
            let circle = Curve::Circle { frame: Frame { origin: middles[wide], ..*frame }, radius: radii[wide] };
            let cuts = Segment { curve: circle, ..piece }.facets(DISTANCE, &[])?;
            let surface =
                round(frame, *middles, *radii).ok_or_else(|| Error::broken("a round side without an axis"))?;
            Ok((surface, cuts))
        }
        Shape::Spline(_) | Shape::Between(_) => Err(Error::broken("a spline surface is not simple")),
    }
}

/// The cylinder or the cone between two circles around the z axis of a frame.
pub(crate) fn round(frame: &Frame, middles: [Vec3; 2], radii: [f64; 2]) -> Option<Surface> {
    if (radii[0] - radii[1]).abs() < 1e-9 {
        return Some(Surface::Cylinder { frame: Frame { origin: middles[0], ..*frame }, radius: radii[0] });
    }
    // The cone opens along its axis
    let (narrow, wide) = if radii[1] > radii[0] { (0, 1) } else { (1, 0) };
    let way = middles[wide] - middles[narrow];
    let half_angle = (radii[wide] - radii[narrow]).atan2(way.length());
    Some(Surface::Cone { frame: Frame::new(middles[narrow], way, frame.x)?, radius: radii[narrow], half_angle })
}

/// The plane through points, when there is one.
pub(crate) fn flat(points: &[Vec3]) -> Option<Frame> {
    let most = |of: &dyn Fn(Vec3) -> f64| {
        points.iter().copied().fold((0.0, points[0]), |best, p| if of(p) > best.0 { (of(p), p) } else { best }).1
    };
    let first = points[0];
    let along = most(&|p| (p - first).length()) - first;
    let beside = most(&|p| (p - first).cross(along).length()) - first;
    let frame = Frame::new(first, along.cross(beside), along)?;
    holds(&frame, points).then_some(frame)
}

/// Do points lie in the plane of a frame?
pub(crate) fn holds(frame: &Frame, points: &[Vec3]) -> bool {
    points.iter().all(|p| (*p - frame.origin).dot(frame.z).abs() <= 1e-9)
}

/// Where the sections lie along v: every section is as far from the one before as the mean of the chords between them,
/// drawn at even steps of u from 0 to 1. On a closed outline 0 and 1 are the same place, and it counts twice.
/// The second result is the mean length of the whole way.
pub(crate) fn places(track: &Track, around: bool) -> Result<(Vec<f64>, f64)> {
    let chord = |k: usize| -> Vec<Vec3> {
        let mut u = k as f64 / (CHORDS - 1) as f64;
        let mut strip = 0;
        while strip + 1 < track.strips.len() && u > track.strips[strip].share {
            u -= track.strips[strip].share;
            strip += 1;
        }
        let share = (u / track.strips[strip].share).min(1.0);
        (0..track.stops.len()).map(|section| track.at(section, strip, share).0).collect()
    };
    let chords: Vec<Vec<Vec3>> = (0..CHORDS).map(chord).collect();
    let count = track.stops.len();
    let mut places = vec![0.0];
    for i in 1..if around { count + 1 } else { count } {
        let step: f64 = chords.iter().map(|way| (way[i % count] - way[i - 1]).length()).sum();
        if step <= 1e-9 * CHORDS as f64 {
            return Err(Error::refused("two neighbouring sections are the same"));
        }
        places.push(places[i - 1] + step);
    }
    let whole = places[places.len() - 1];
    Ok((places.iter().map(|place| place / whole).collect(), whole / CHORDS as f64))
}
