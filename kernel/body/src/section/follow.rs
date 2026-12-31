// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves without a name, followed on their exact surface from a line through the mesh that lies near them.

use super::look::Look;
use crate::measure::Ground;
use geom::{Curve, Derivatives, Frame, Segment, Spline, Surface};
use num::Vec3;
use std::sync::Arc;

/// How far a followed curve may lie beside the true one, in millimetres.
pub(crate) const LIMIT: f64 = 1e-6;
/// A step this short has arrived, in millimetres.
const ARRIVED: f64 = 1e-11;
/// The last step may not be longer than this, in millimetres: where rounding ends in a place far from the origin.
const SETTLED: f64 = 1e-8;
/// So often a stretch can be halved.
const HALVINGS: u32 = 24;
/// A stretch turns by no more than this, in radians, so that one cubic can stand for it.
const BEND: f64 = 0.7;
/// Exact places this close to a line are one, in millimetres, and the same for a circle.
const NAMED: f64 = 1e-9;
const ROUND: f64 = 1e-8;

/// What picks the curve on its surface.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Rule {
    /// The plane at a height along its normal.
    Plane { normal: Vec3, height: f64 },
    /// The places where the look only touches the surface.
    Turn(Look),
}

/// A place of a curve and the direction in which it runs, forwards or backwards.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub point: Vec3,
    pub way: Vec3,
}

/// A curve on a surface, given by a rule.
pub(crate) struct Track<'a> {
    pub ground: &'a Ground<'a>,
    pub rule: Rule,
}

/// One cubic between two places: the directions are derivatives by a parameter from 0 to 1.
struct Step {
    ends: [Vec3; 2],
    ways: [Vec3; 2],
}

impl Step {
    fn at(&self, s: f64) -> Vec3 {
        let r = 1.0 - s;
        self.ends[0] * (r * r * (1.0 + 2.0 * s)) + self.ends[1] * (s * s * (3.0 - 2.0 * s)) + self.ways[0] * (s * r * r)
            - self.ways[1] * (s * s * r)
    }
}

impl Track<'_> {
    /// The value that is 0 on the curve, and how it changes with u and v.
    fn value(&self, d: &Derivatives) -> [f64; 3] {
        match self.rule {
            Rule::Plane { normal, height } => [d.point.dot(normal) - height, d.u.dot(normal), d.v.dot(normal)],
            Rule::Turn(look) => {
                let way = look.at(d.point);
                let normal = d.u.cross(d.v);
                // With a viewer in one place the way changes with the place, but only along the surface
                let by_u = d.uu.cross(d.v) + d.u.cross(d.uv);
                let by_v = d.uv.cross(d.v) + d.u.cross(d.vv);
                [normal.dot(way), by_u.dot(way), by_v.dot(way)]
            }
        }
    }

    /// Back into the range of a spline surface: around where it is closed, and to its border elsewhere.
    fn inside(&self, at: [f64; 2]) -> [f64; 2] {
        let Surface::Spline(spline) = self.ground.surface else { return at };
        let one = |t: f64, (first, last): (f64, f64), closed: bool| match closed {
            true if !(first..=last).contains(&t) => first + (t - first).rem_euclid(last - first),
            _ => t.clamp(first, last),
        };
        [one(at[0], spline.domain_u(), spline.is_closed_u()), one(at[1], spline.domain_v(), spline.is_closed_v())]
    }

    /// The border of an open spline surface beyond which a place lies, along u and along v.
    fn stops(&self, at: [f64; 2]) -> [Option<f64>; 2] {
        let Surface::Spline(spline) = self.ground.surface else { return [None; 2] };
        let one = |t: f64, (first, last): (f64, f64), closed: bool| {
            let stop = t.clamp(first, last);
            (!closed && stop != t).then_some(stop)
        };
        [one(at[0], spline.domain_u(), spline.is_closed_u()), one(at[1], spline.domain_v(), spline.is_closed_v())]
    }

    /// The place of the curve in the plane through a point near it, at right angles to `across`.
    pub fn place(&self, near: Vec3, across: Vec3) -> Option<Place> {
        let foot = self.ground.nearest(near);
        let mut at = [foot.u, foot.v];
        let mut last = f64::INFINITY;
        for _ in 0..40 {
            let d = self.ground.surface.derivatives(at[0], at[1]);
            let [value, by_u, by_v] = self.value(&d);
            let (off, off_u, off_v) = ((d.point - near).dot(across), d.u.dot(across), d.v.dot(across));
            let det = by_u * off_v - by_v * off_u;
            let mut step = [(value * off_v - by_v * off) / det, (by_u * off - value * off_u) / det];
            // Beyond the border of a spline surface there is nothing: then the place on the border itself
            let ends = self.stops([at[0] - step[0], at[1] - step[1]]);
            match ends {
                [Some(u), None] => step = [at[0] - u, value / by_v + (at[0] - u) * -by_u / by_v],
                [None, Some(v)] => step = [value / by_u + (at[1] - v) * -by_v / by_u, at[1] - v],
                _ => {}
            }
            let length = (d.u * step[0] + d.v * step[1]).length();
            if !length.is_finite() {
                return None;
            }
            if length <= ARRIVED || length >= last && last <= SETTLED {
                let way = (d.v * by_u - d.u * by_v).unit()?;
                return Some(Place { point: d.point, way });
            }
            last = length;
            at = self.inside([at[0] - step[0], at[1] - step[1]]);
        }
        None
    }

    /// The curve beside a line through the mesh, from its first point to its last one. The ends are known; `None` for a
    /// curve that goes around. `None` when it cannot be followed.
    pub fn curve(&self, guide: &[Vec3], ends: Option<[Vec3; 2]>) -> Option<Vec<Segment>> {
        let guide = thinned(guide, ends);
        if guide.len() < 2 {
            return None;
        }
        let last = guide.len() - 1;
        let way = |i: usize| {
            let round = ends.is_none();
            let before = if i > 0 {
                guide[i - 1]
            } else if round {
                guide[last - 1]
            } else {
                guide[0]
            };
            let after = if i < last {
                guide[i + 1]
            } else if round {
                guide[1]
            } else {
                guide[last]
            };
            // On a ring two points can lie opposite each other
            (after - before).unit().or_else(|| (guide[i.max(1)] - guide[i.max(1) - 1]).unit())
        };
        let mut nodes: Vec<Place> = Vec::new();
        let mut lead: Vec<Segment> = Vec::new();
        let mut tail: Vec<Segment> = Vec::new();
        let mut turned = 0.0;
        for i in 0..=last {
            let across = way(i)?;
            if i > 0 && i < last {
                turned += angle(way(i - 1)?, across);
                // Even a curve that seems straight gets some places of its own
                let share = i % (last / 4).max(1) == 0;
                if turned < BEND / 2.0 && !share {
                    continue;
                }
                turned = 0.0;
            }
            if i == last && ends.is_none() {
                nodes.push(*nodes.first()?);
                break;
            }
            let found = self.place(guide[i], across)?;
            nodes.push(Place { point: found.point, way: along(found.way, across) });
            // A corner can lie beside the curve, where a file has a gap or the mesh had to do
            if let Some([start, end]) = ends {
                let (first, own) = (i == 0, if i == 0 { start } else { end });
                if (first || i == last) && (found.point - own).length() > LIMIT {
                    let (from, to) = if first { (start, found.point) } else { (found.point, end) };
                    if first { &mut lead } else { &mut tail }.extend(line(from, to));
                } else if (first || i == last)
                    && let Some(node) = nodes.last_mut()
                {
                    node.point = own;
                }
            }
        }
        let (mut steps, mut seen) = (Vec::new(), Vec::new());
        for pair in nodes.windows(2) {
            self.divide([pair[0], pair[1]], HALVINGS, &mut steps, &mut seen)?;
        }
        if steps.is_empty() {
            lead.extend(tail);
            return Some(lead);
        }
        let named = if ends.is_some() { named(&steps, &seen) } else { ring(&steps, &seen) };
        lead.push(named.unwrap_or_else(|| joined(&steps)));
        lead.extend(tail);
        Some(lead)
    }

    /// The cubics between two places, short enough for the limit, and the exact places that were compared.
    fn divide(&self, [a, b]: [Place; 2], left: u32, steps: &mut Vec<Step>, seen: &mut Vec<Vec3>) -> Option<()> {
        let chord = b.point - a.point;
        let length = chord.length();
        if length <= ARRIVED {
            return Some(());
        }
        let across = chord / length;
        let (first, second) = (a.way.dot(across), b.way.dot(across));
        let mut near = (a.point + b.point) / 2.0;
        let is_even = first > 0.5 && second > 0.5;
        if is_even {
            // Along the chord both the curve and the cubic move evenly, so that they are compared at the same place
            let ways = [a.way * (length / first), b.way * (length / second)];
            let step = Step { ends: [a.point, b.point], ways };
            let mut off: f64 = 0.0;
            let mut found = Vec::with_capacity(3);
            for s in [0.25, 0.5, 0.75] {
                let place = self.place(step.at(s), across)?;
                off = off.max((place.point - step.at(s)).length());
                found.push(place.point);
            }
            if off <= 0.8 * LIMIT {
                steps.push(step);
                seen.push(a.point);
                seen.extend(found);
                seen.push(b.point);
                return Some(());
            }
            near = step.at(0.5);
        }
        if left == 0 {
            return None;
        }
        let place = self.place(near, across)?;
        let middle = Place { point: place.point, way: along(place.way, across) };
        // A place that is not between the two belongs to another branch
        let share = (middle.point - a.point).dot(across) / length;
        if !(0.05..=0.95).contains(&share) || (middle.point - near).length() > length {
            return None;
        }
        self.divide([a, middle], left - 1, steps, seen)?;
        self.divide([middle, b], left - 1, steps, seen)
    }
}

/// A curve given by a function of a parameter, between two values of it: a line or an arc where it is one within 1e-8 mm,
/// otherwise a spline of degree 3 at most 1e-6 mm beside it. The function has to be smooth between the two, and right to
/// about 1e-11 mm. `None` where it has no value, and where the curve cannot be followed, as at a kink.
pub fn by_parameter(at: &dyn Fn(f64) -> Option<Vec3>, start: f64, end: f64) -> Option<Segment> {
    by_parts(at, &[start, end])
}

/// The same for a function that is smooth only between neighbouring `stops`, as one that follows a spline: at its knots
/// the direction goes on, but the bend can jump. The first and the last stop are the ends. Followed across such places the
/// curve would get hundreds of tiny pieces there, because its direction cannot be measured well.
pub fn by_parts(at: &dyn Fn(f64) -> Option<Vec3>, stops: &[f64]) -> Option<Segment> {
    if !stops.iter().all(|t| t.is_finite()) {
        return None;
    }
    let at = &|t: f64| at(t).filter(|p| p.is_finite());
    let (mut steps, mut seen) = (Vec::new(), Vec::new());
    let first = if stops.len() == 2 { 4 } else { 1 };
    for ends in stops.windows(2) {
        let (start, end) = (ends[0], ends[1]);
        // Differences over this part of the range, right to its fourth power
        let h = (end - start) * 1e-3;
        let place = |t: f64| -> Option<Place> {
            let point = at(t)?;
            let inwards = |h: f64| -> Option<Vec3> {
                let [a, b, c, d] = [at(t + h)?, at(t + 2.0 * h)?, at(t + 3.0 * h)?, at(t + 4.0 * h)?];
                Some((point * -25.0 + a * 48.0 - b * 36.0 + c * 16.0 - d * 3.0) / (12.0 * h))
            };
            let share = (t - start) / (end - start);
            let way = if share < 0.0025 {
                inwards(h)?
            } else if share > 0.9975 {
                inwards(-h)?
            } else {
                let [a, b, c, d] = [at(t - 2.0 * h)?, at(t - h)?, at(t + h)?, at(t + 2.0 * h)?];
                (a - d + (c - b) * 8.0) / (12.0 * h)
            };
            Some(Place { point, way })
        };
        let stop = |i: usize| if i == first { end } else { start + (end - start) * i as f64 / first as f64 };
        let mut nodes = Vec::with_capacity(first + 1);
        for i in 0..=first {
            nodes.push((stop(i), place(stop(i))?));
        }
        for pair in nodes.windows(2) {
            halved(at, &place, [pair[0], pair[1]], HALVINGS, &mut steps, &mut seen)?;
        }
    }
    let is_ring = (steps.first()?.ends[0] - steps.last()?.ends[1]).length() <= LIMIT;
    let found = if is_ring { ring(&steps, &seen) } else { named(&steps, &seen) };
    Some(found.unwrap_or_else(|| joined(&steps)))
}

fn halved(
    at: &dyn Fn(f64) -> Option<Vec3>,
    place: &dyn Fn(f64) -> Option<Place>,
    [a, b]: [(f64, Place); 2],
    left: u32,
    steps: &mut Vec<Step>,
    seen: &mut Vec<Vec3>,
) -> Option<()> {
    let width = b.0 - a.0;
    let step = Step { ends: [a.1.point, b.1.point], ways: [a.1.way * width, b.1.way * width] };
    let mut off: f64 = 0.0;
    let mut found = Vec::with_capacity(3);
    for s in [0.25, 0.5, 0.75] {
        let p = at(a.0 + width * s)?;
        off = off.max((p - step.at(s)).length());
        found.push(p);
    }
    if off <= 0.8 * LIMIT {
        steps.push(step);
        seen.push(a.1.point);
        seen.extend(found);
        seen.push(b.1.point);
        return Some(());
    }
    let t = a.0 + width / 2.0;
    if left == 0 {
        return None;
    }
    let middle = (t, place(t)?);
    halved(at, place, [a, middle], left - 1, steps, seen)?;
    halved(at, place, [middle, b], left - 1, steps, seen)
}

fn along(way: Vec3, other: Vec3) -> Vec3 {
    if way.dot(other) < 0.0 { -way } else { way }
}

fn angle(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// The guide with its true ends, without points that lie on each other.
fn thinned(guide: &[Vec3], ends: Option<[Vec3; 2]>) -> Vec<Vec3> {
    let inner = match ends {
        Some(_) => &guide[1.min(guide.len())..guide.len().saturating_sub(1).max(1.min(guide.len()))],
        None => guide,
    };
    let length: f64 = guide.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum();
    // The facets lie up to 0.002 mm beside the surface, so that shorter steps lead anywhere
    let least = (geom::DISTANCE * 5.0).min(length / 8.0);
    let mut kept: Vec<Vec3> = Vec::with_capacity(guide.len());
    kept.extend(ends.map(|[start, _]| start));
    for &p in inner {
        if kept.last().is_none_or(|&q| (p - q).length() > least) {
            kept.push(p);
        }
    }
    let end = ends.map(|[_, end]| end).or(guide.last().copied());
    if let Some(end) = end {
        while kept.len() > 1 && (kept[kept.len() - 1] - end).length() <= least {
            kept.pop();
        }
        kept.push(end);
    }
    kept
}

/// A straight piece, none between two points that are one.
pub(crate) fn line(from: Vec3, to: Vec3) -> Option<Segment> {
    let length = (to - from).length();
    let direction = (to - from).unit().filter(|_| length > super::SAME)?;
    Some(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: length })
}

/// The steps as one spline of degree 3 whose derivative does not jump.
fn joined(steps: &[Step]) -> Segment {
    let mut at = 0.0;
    let mut knots = vec![at; 4];
    let mut points = vec![steps[0].ends[0]];
    let mut width = (steps[0].ends[1] - steps[0].ends[0]).length();
    for (i, step) in steps.iter().enumerate() {
        if i > 0 {
            // As fast behind the knot as before it
            let faster = step.ways[0].length() / steps[i - 1].ways[1].length();
            width = if faster.is_finite() && faster > 0.0 {
                width * faster
            } else {
                (step.ends[1] - step.ends[0]).length()
            };
        }
        at += width;
        let is_last = i + 1 == steps.len();
        points.extend([step.ends[0] + step.ways[0] / 3.0, step.ends[1] - step.ways[1] / 3.0]);
        if is_last {
            points.push(step.ends[1]);
        }
        knots.extend(vec![at; if is_last { 4 } else { 2 }]);
    }
    let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: at }
}

/// The line or the arc on which all places lie.
fn named(steps: &[Step], seen: &[Vec3]) -> Option<Segment> {
    let (start, end) = (steps.first()?.ends[0], steps.last()?.ends[1]);
    let straight = line(start, end)?;
    let is_on = |curve: &Curve, reach: f64| seen.iter().all(|&p| super::misses(curve, p) <= reach);
    if is_on(&straight.curve, NAMED) {
        return Some(straight);
    }
    let curve = circle(steps, seen)?;
    is_on(&curve, ROUND).then_some(())?;
    let mut angle = 0.0;
    for &p in &seen[1..] {
        angle = geom::angle_near(curve.nearest(p), angle);
    }
    Some(Segment { curve, start: 0.0, end: angle })
}

/// The whole circle on which all places lie.
fn ring(steps: &[Step], seen: &[Vec3]) -> Option<Segment> {
    let curve = circle(steps, seen)?;
    let is_on = seen.iter().all(|&p| super::misses(&curve, p) <= ROUND);
    is_on.then_some(Segment { curve, start: 0.0, end: std::f64::consts::TAU })
}

/// The circle through three places, from the first one on and in the direction of the way.
fn circle(steps: &[Step], seen: &[Vec3]) -> Option<Curve> {
    let start = steps.first()?.ends[0];
    let (a, b) = (seen[seen.len() / 3] - start, seen[2 * seen.len() / 3] - start);
    let normal = a.cross(b);
    let square = normal.dot(normal);
    if square <= 0.0 {
        return None;
    }
    let to_centre = (b * a.dot(a) - a * b.dot(b)).cross(normal) / (2.0 * square);
    let radius = to_centre.length();
    let way = steps[0].ways[0];
    // Counter-clockwise around the axis
    let axis = if (-to_centre).cross(way).dot(normal) < 0.0 { -normal } else { normal };
    let frame = Frame::new(start + to_centre, axis, -to_centre)?;
    (radius.is_finite() && radius < 1e6).then_some(Curve::Circle { frame, radius })
}
