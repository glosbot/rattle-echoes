// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves in space, turned around the axis into the half plane beside it.

use super::JOINT;
use geom::{Curve, Frame, Hyperbola, Segment, Spline};
use num::{Error, Result, Vec3, root};
use std::sync::Arc;

/// What lies this close to a line or a plane, in millimetres, lies on it.
const ON: f64 = 1e-9;
/// So many places of a curve, or of a span of a spline, are looked at to find where it comes to the axis.
const LOOKS: usize = 24;
/// A curve that comes this close to the axis, in millimetres, goes through it.
const THROUGH: f64 = 1e-7;
/// Less than this between two directions of length 1 is no slant.
const SLANT: f64 = 1e-6;

/// The half plane beside an axis: x is the height along it, y the distance from it.
pub(super) struct Half {
    pub origin: Vec3,
    /// Of length 1.
    pub along: Vec3,
}

impl Half {
    /// The way from the axis to a point, square to the axis.
    pub fn out(&self, p: Vec3) -> Vec3 {
        self.aside(p - self.origin)
    }

    /// The part of a way that runs square to the axis.
    pub fn aside(&self, way: Vec3) -> Vec3 {
        way - self.along * way.dot(self.along)
    }

    /// The place in the half plane to which a point turns.
    pub fn place(&self, p: Vec3) -> Vec3 {
        Vec3::new((p - self.origin).dot(self.along), self.out(p).length(), 0.0)
    }

    pub fn height(&self, p: Vec3) -> f64 {
        (p - self.origin).dot(self.along)
    }
}

/// A line between two places of the half plane. None when they are one.
fn line(from: Vec3, to: Vec3) -> Option<Segment> {
    let way = to - from;
    let direction = way.unit().filter(|_| way.length() > ON)?;
    Some(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() })
}

/// A curve as it comes to lie in the half plane when it turns around the axis: exact for lines, and for every curve in a
/// plane through the axis; otherwise a spline within `limit`. A curve that stays at one height borders nothing and gives
/// none.
pub(super) fn half(around: &Half, curve: &Segment, limit: f64) -> Result<Vec<Segment>> {
    if let Curve::Line { .. } = curve.curve {
        return straight(around, curve);
    }
    if stays_level(around, curve) {
        return Ok(Vec::new());
    }
    match beside(around, curve) {
        Some(out) => Ok(flat(around, curve, out)),
        None => bent(around, curve, limit),
    }
}

/// Whether a curve stays at one height.
fn stays_level(around: &Half, curve: &Segment) -> bool {
    match &curve.curve {
        Curve::Line { direction, .. } => direction.dot(around.along).abs() * curve.length() <= JOINT,
        Curve::Circle { frame, radius: size } | Curve::Ellipse { frame, major: size, .. } => {
            frame.x.dot(around.along).hypot(frame.y.dot(around.along)) * size <= ON
        }
        Curve::Spline(spline) => {
            let heights = spline.points.iter().map(|&p| around.height(p));
            let (low, high) = heights.fold((f64::INFINITY, -f64::INFINITY), |(a, b), h| (a.min(h), b.max(h)));
            high - low <= ON
        }
    }
}

/// At a slant to the axis a line turns into a hyperbola whose tip is where the two are nearest.
fn straight(around: &Half, curve: &Segment) -> Result<Vec<Segment>> {
    let ends = [curve.start_point(), curve.end_point()];
    let Some(way) = (ends[1] - ends[0]).unit() else { return Ok(Vec::new()) };
    let (rise, aside) = (way.dot(around.along), around.aside(way));
    if stays_level(around, curve) {
        return Ok(Vec::new());
    }
    let [from, to] = ends.map(|p| around.place(p));
    let slope = aside.length();
    let nearest = if slope > 0.0 { -around.out(ends[0]).dot(aside) / (slope * slope) } else { 0.0 };
    let length = (ends[1] - ends[0]).length();
    // How far the hyperbola hangs below the line between its ends: at most this
    let chord = |s: f64| {
        let p = around.place(ends[0] + way * s);
        (from + (to - from) * ((p.x - from.x) / (to.x - from.x)) - p).length()
    };
    let sags = [0.25, 0.5, 0.75].into_iter().map(|part| chord(length * part)).fold(0.0, f64::max);
    let tip = ends[0] + way * nearest;
    let gap = around.out(tip).length();
    if gap <= ON && nearest > 0.0 && nearest < length {
        let on_axis = Vec3::new(around.height(tip), 0.0, 0.0);
        return Ok([line(from, on_axis), line(on_axis, to)].into_iter().flatten().collect());
    }
    if sags <= ON || gap <= ON {
        return Ok(line(from, to).into_iter().collect());
    }
    let frame = Frame {
        origin: Vec3::new(around.height(tip), 0.0, 0.0),
        x: Vec3::Y,
        y: Vec3::X * rise.signum(),
        z: Vec3::Z * -rise.signum(),
    };
    let hyperbola = Hyperbola::new(frame, gap, gap * rise.abs() / slope)?;
    let at = |s: f64| ((s - nearest) * slope / gap).asinh();
    Ok(vec![hyperbola.piece(at(0.0), at(length))?])
}

/// The direction from the axis in which a curve lies wholly, when it is in one plane with the axis.
fn beside(around: &Half, curve: &Segment) -> Option<Vec3> {
    let points: Vec<Vec3> = match &curve.curve {
        Curve::Line { origin, direction } => vec![*origin, *origin + *direction],
        Curve::Circle { frame, radius: size } | Curve::Ellipse { frame, major: size, .. } => {
            let Frame { origin, x, y, .. } = *frame;
            vec![origin, origin + x * *size, origin + y * *size]
        }
        Curve::Spline(spline) => spline.points.clone(),
    };
    let length = |p: &Vec3| around.out(*p).length();
    let out = around.out(*points.iter().max_by(|a, b| length(a).total_cmp(&length(b)))?).unit()?;
    let across = around.along.cross(out);
    points.iter().all(|&p| (p - around.origin).dot(across).abs() <= ON).then_some(out)
}

/// A curve in one plane with the axis is the same curve again. What lies on the other side of the axis turns over.
fn flat(around: &Half, curve: &Segment, out: Vec3) -> Vec<Segment> {
    let aside = |t: f64| (curve.curve.point(t) - around.origin).dot(out);
    let speed = |t: f64| curve.curve.derivatives(t)[1].dot(out);
    let mut stops = vec![curve.start];
    let looks = looks(curve);
    for pair in looks.windows(2) {
        let (a, b) = (aside(pair[0]), aside(pair[1]));
        if a * b < 0.0 {
            stops.extend(root(|t| (aside(t), speed(t)), pair[0], pair[1]));
        } else if b == 0.0 && pair[1] != curve.end {
            stops.push(pair[1]);
        }
    }
    stops.push(curve.end);
    let mut pieces = Vec::new();
    for pair in stops.windows(2) {
        let side = if aside((pair[0] + pair[1]) / 2.0) < 0.0 { -1.0 } else { 1.0 };
        let turn = |v: Vec3| Vec3::new(v.dot(around.along), v.dot(out) * side, 0.0);
        let at = |p: Vec3| turn(p - around.origin);
        let own = |frame: &Frame| {
            let (x, y) = (turn(frame.x), turn(frame.y));
            Frame { origin: at(frame.origin), x, y, z: x.cross(y) }
        };
        let curve = match &curve.curve {
            Curve::Line { origin, direction } => Curve::Line { origin: at(*origin), direction: turn(*direction) },
            Curve::Circle { frame, radius } => Curve::Circle { frame: own(frame), radius: *radius },
            Curve::Ellipse { frame, major, minor } => {
                Curve::Ellipse { frame: own(frame), major: *major, minor: *minor }
            }
            Curve::Spline(spline) => {
                let points = spline.points.iter().map(|&p| at(p)).collect();
                Curve::Spline(Arc::new(Spline { points, ..(**spline).clone() }))
            }
        };
        pieces.push(Segment { curve, start: pair[0], end: pair[1] });
    }
    pieces
}

/// Parameters along a curve, close enough to each other to see every turn of an ordinary one.
pub(super) fn looks(curve: &Segment) -> Vec<f64> {
    let part = |a: f64, b: f64, i: usize| a + (b - a) * i as f64 / LOOKS as f64;
    let mut stops = vec![curve.start, curve.end];
    if let Curve::Spline(spline) = &curve.curve {
        let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
        stops.extend(spline.knots.iter().copied().filter(|&t| low < t && t < high));
    }
    stops.sort_by(f64::total_cmp);
    stops.dedup();
    if curve.end < curve.start {
        stops.reverse();
    }
    let mut all = vec![stops[0]];
    for pair in stops.windows(2) {
        all.extend((1..LOOKS).map(|i| part(pair[0], pair[1], i)));
        all.push(pair[1]);
    }
    all
}

/// The place on the axis from which every point of a circle is equally far: there is one when its own axis meets this one.
fn same_distance(around: &Half, curve: &Segment) -> Option<Vec3> {
    let Curve::Circle { frame, .. } = &curve.curve else { return None };
    let (out, aside) = (around.out(frame.origin), around.aside(frame.z));
    let across = around.along.cross(aside).unit()?;
    if aside.length() <= SLANT || out.dot(across).abs() > ON {
        return None;
    }
    let centre = frame.origin - frame.z * (out.dot(aside) / aside.dot(aside));
    Some(Vec3::new(around.height(centre), 0.0, 0.0))
}

/// The arc around a place on the axis from one place of the half plane to another. None when they are one.
fn arc(centre: Vec3, ends: [Vec3; 2]) -> Option<Segment> {
    // The angle from the axis lies between 0 and 180 degrees
    let [from, to] = ends.map(|p| (p.y - centre.y).atan2(p.x - centre.x));
    let radius = (ends[0] - centre).length();
    let z = Vec3::Z * if to < from { -1.0 } else { 1.0 };
    let curve = Curve::Circle { frame: Frame { origin: centre, x: Vec3::X, y: z.cross(Vec3::X), z }, radius };
    ((to - from).abs() * radius > ON).then_some(Segment { curve, start: from * z.z, end: to * z.z })
}

/// Any other curve is followed.
fn bent(around: &Half, curve: &Segment, limit: f64) -> Result<Vec<Segment>> {
    // Half of the change of the square of the distance: it is 0 where the curve comes nearest to the axis
    let nearing = |t: f64| {
        let [p, by, _] = curve.curve.derivatives(t);
        around.out(p).dot(around.aside(by))
    };
    let mut stops = vec![curve.start];
    for pair in looks(curve).windows(2) {
        // A turn may also lie right at a place that is looked at
        let is_at = |speed: f64| speed == 0.0 && pair[1] != curve.end;
        let turn = if is_at(nearing(pair[1])) {
            Some(pair[1])
        } else if nearing(pair[0]) * nearing(pair[1]) < 0.0 {
            root(|t| (nearing(t), 0.0), pair[0], pair[1])
        } else {
            None
        };
        stops.extend(turn.filter(|&t| around.out(curve.curve.point(t)).length() <= THROUGH));
        // A whole circle goes up and comes down again, often on the same way
        let rise = |t: f64| {
            let [_, first, second] = curve.curve.derivatives(t);
            (first.dot(around.along), second.dot(around.along))
        };
        let (low, high) = (pair[0].min(pair[1]), pair[0].max(pair[1]));
        if !matches!(curve.curve, Curve::Spline(_)) {
            if is_at(rise(pair[1]).0) {
                stops.push(pair[1]);
            } else if rise(low).0 * rise(high).0 < 0.0 {
                stops.extend(root(rise, low, high));
            }
        }
    }
    stops.push(curve.end);
    let centre = same_distance(around, curve);
    let mut pieces = Vec::new();
    for pair in stops.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let last = (to - from).abs();
        if last == 0.0 {
            continue;
        }
        if let Some(centre) = centre {
            let ends = [from, to].map(|t| around.place(curve.curve.point(t)));
            pieces.extend(arc(centre, ends));
            continue;
        }
        let at = |t: f64| from + (to - from) * (t / last);
        let kinks: Vec<f64> = match &curve.curve {
            Curve::Spline(spline) => {
                let inside = spline.knots.iter().map(|&knot| (knot - from) / (to - from) * last);
                let mut inside: Vec<f64> = inside.filter(|&t| t > 0.0 && t < last).collect();
                inside.sort_by(f64::total_cmp);
                inside.dedup();
                inside
            }
            _ => Vec::new(),
        };
        let spline = Spline::along(last, &kinks, limit / 2.0, &|t| Ok(around.place(curve.curve.point(at(t)))));
        let spline = spline.map_err(|_| {
            let Vec3 { x, y, z } = curve.curve.point(at(last / 2.0));
            Error::limit(format!("the curve near ({x:.4}, {y:.4}, {z:.4}) cannot be followed around the axis"))
        })?;
        pieces.push(whole(spline, limit));
    }
    Ok(pieces)
}

/// A spline from its first to its last knot, or the line or the arc that it is within `limit`.
pub(super) fn whole(spline: Spline, limit: f64) -> Segment {
    let (start, end) = spline.domain();
    let (first, last) = (spline.points[0], spline.points[spline.points.len() - 1]);
    if let Some(line) = line(first, last)
        && let Curve::Line { direction, .. } = line.curve
        && spline.points.iter().all(|&p| (p - first).cross(direction).length() <= limit)
        && spline.points.windows(2).all(|pair| (pair[1] - pair[0]).dot(direction) >= 0.0)
    {
        return line;
    }
    round(&spline, limit).unwrap_or(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}

/// The arc from the first to the last place of a spline, when no place of it is farther from the arc than `limit`.
fn round(spline: &Spline, limit: f64) -> Option<Segment> {
    let (start, end) = spline.domain();
    let at = |part: f64| spline.point(start + (end - start) * part);
    let [a, b, c] = [at(0.0), at(0.4), at(0.8)];
    // The centre is as far from the first place as from the other two
    let (p, q) = (b - a, c - a);
    let twice = 2.0 * (p.x * q.y - p.y * q.x);
    let (pp, qq) = (p.dot(p), q.dot(q));
    let mut centre = a + Vec3::new((q.y * pp - p.y * qq) / twice, (p.x * qq - q.x * pp) / twice, 0.0);
    if centre.y.abs() <= limit {
        centre.y = 0.0;
    }
    let radius = (a - centre).length();
    if !radius.is_finite() || radius > 1e4 * p.length() {
        return None;
    }
    let piece = Segment { curve: Curve::Spline(Arc::new(spline.clone())), start, end };
    let mut looks = looks(&piece).into_iter().step_by(4).map(|t| spline.point(t)).collect::<Vec<_>>();
    looks.push(at(1.0));
    if looks.iter().any(|&p| ((p - centre).length() - radius).abs() > limit) {
        return None;
    }
    let turns = p.x * q.y - p.y * q.x > 0.0;
    let z = if turns { Vec3::Z } else { -Vec3::Z };
    let curve = Curve::Circle { frame: Frame { origin: centre, x: Vec3::X, y: z.cross(Vec3::X), z }, radius };
    let from = curve.nearest(a);
    let mut to = from;
    for &p in &looks {
        let next = geom::angle_near(curve.nearest(p), to);
        // It may not turn back
        if next < to - 1e-9 {
            return None;
        }
        to = next;
    }
    Some(Segment { curve, start: from, end: to })
}
