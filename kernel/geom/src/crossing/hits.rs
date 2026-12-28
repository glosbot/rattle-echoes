// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a curve meets a surface or another curve.

use super::area::{Area, Side, TOUCH};
use super::cells::{Cells, holds};
use super::meet::steps;
use super::pairs::{MOST, Pair, TOO_CLOSE, each};
use crate::spline::basis::{part_with, smooth_parts, span_inside};
use crate::{Curve, Segment, Spline, angle_near};
use num::Vec3;

/// Curves that lie on each other for less than this only touch, when there is a place between where they do.
const SHORT: f64 = 0.05;

/// More pairs of cells than two curves need; to look at so many takes about a second. Curves that cross need a few
/// hundred. Those that run side by side need the most: half circles around one centre, with a radius of 100 mm, need
/// 98 000 when they are 2 `TOUCH` apart and 11 000 at 100 `TOUCH`; with 1000 mm it is 176 000 at 5 `TOUCH`. Only where long
/// curves stay nearer than that, and yet do not come within `TOUCH`, the search gives up.
const MOST_OF_CURVES: usize = 200_000;

/// Curves that touch in more places, each closer than `SHORT` to another, run along each other at just about `TOUCH`:
/// every place on them would be one. Curves that touch or end on each other show up to 3.
const MOST_IN_A_ROW: usize = 50;

/// A place where a curve meets a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The parameter of the curve.
    pub t: f64,
    /// The parameters of the surface.
    pub u: f64,
    /// See `u`.
    pub v: f64,
    /// The point there, in millimetres.
    pub point: Vec3,
    /// The curve does not go through the surface here, it only comes to it and leaves it on the same side.
    pub touches: bool,
}

/// A place where two curves meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meeting {
    /// The parameter of the first curve.
    pub t: f64,
    /// The parameter of the second curve.
    pub other_t: f64,
    /// The point there, in millimetres.
    pub point: Vec3,
    /// Both run in the same direction here.
    pub touches: bool,
}

/// What a curve has in common with a surface or another curve: single places, and the pieces from one parameter of the
/// (first) curve to another, larger one, in which the two lie on each other within `TOUCH`.
#[derive(Clone, Debug, PartialEq)]
pub struct Common<T> {
    /// The single places.
    pub places: Vec<T>,
    /// The pieces, each from its smaller to its larger parameter.
    pub along: Vec<(f64, f64)>,
}

/// Where a piece of a curve meets an area.
pub fn curve_and_surface(curve: &Segment, area: &Area) -> Result<Common<Hit>, &'static str> {
    curve.check()?;
    area.check()?;
    let thread = Thread::new(curve);
    let Some(side) = area.side(Some(thread.net.bounds())) else {
        return Err("the surface has no end");
    };
    let mut found = thread_and_side(&thread, &side)?;
    found.places.retain(|hit| side.holds((hit.u, hit.v), hit.point));
    if let super::Borders::Loops(_) = area.borders {
        // A piece on the surface ends where it crosses a border
        let mut cuts: Vec<f64> = Vec::new();
        for edge in &side.edges {
            let common = thread_and_thread(&thread, &Thread::new(edge))?;
            cuts.extend(common.places.iter().map(|place| place.t));
            cuts.extend(common.along.iter().flat_map(|&(from, to)| [from, to]));
        }
        cuts.sort_by(f64::total_cmp);
        let mut along: Vec<(f64, f64)> = Vec::new();
        for (from, to) in found.along {
            let mut ends = vec![from];
            ends.extend(cuts.iter().filter(|&&cut| cut > from && cut < to));
            ends.push(to);
            for pair in ends.windows(2) {
                let point = curve.curve.point((pair[0] + pair[1]) * 0.5);
                let foot = area.surface.nearest(point);
                if side.holds((foot.u, foot.v), point) {
                    match along.last_mut() {
                        Some(last) if last.1 == pair[0] => last.1 = pair[1],
                        _ => along.push((pair[0], pair[1])),
                    }
                }
            }
        }
        found.along = along;
    }
    Ok(found)
}

/// Where the pieces of two curves meet. Curves that run side by side are told apart when the gap is a few `TOUCH` wide. An
/// error when they stay so close to `TOUCH` over a long way that the search would take minutes.
pub fn curve_and_curve(one: &Segment, two: &Segment) -> Result<Common<Meeting>, &'static str> {
    one.check()?;
    two.check()?;
    thread_and_thread(&Thread::new(one), &Thread::new(two))
}

/// A piece of a curve, prepared for a search.
pub(super) struct Thread<'a> {
    curve: &'a Curve,
    low: f64,
    high: f64,
    /// Exactly the same piece as a spline; for arcs its parameters are only nearly the angles.
    net: Spline,
    parts: Vec<f64>,
}

impl<'a> Thread<'a> {
    pub fn new(segment: &'a Segment) -> Thread<'a> {
        let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
        let net = Segment { curve: segment.curve.clone(), start: low, end: high }.to_spline();
        let parts = match &segment.curve {
            Curve::Spline(_) => smooth_parts(&net.knots, net.degree),
            _ => vec![low, high],
        };
        Thread { curve: &segment.curve, low, high, net, parts }
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.net.bounds()
    }

    fn of_net(&self, t: f64) -> f64 {
        match self.curve {
            Curve::Line { .. } | Curve::Spline(_) => t,
            // The angles are the same at the ends of every quarter
            _ if t == self.low || t == self.high => t,
            curve => angle_near(curve.nearest(self.net.point(t)), t),
        }
    }

    pub fn at(&self, t: f64, part: (f64, f64)) -> [Vec3; 3] {
        match self.curve {
            Curve::Spline(spline) => {
                spline.derivatives_in(span_inside(&spline.knots, spline.degree, t.max(part.0), part.1), t)
            }
            curve => curve.derivatives(t),
        }
    }

    fn part(&self, t: f64) -> (f64, f64) {
        part_with(&self.parts, t, true)
    }

    /// The parameter, when it lies in the piece or at most `TOUCH` millimetres outside.
    fn inside(&self, t: f64, way: Vec3) -> Option<f64> {
        let off = (self.low - t).max(t - self.high);
        if off <= 0.0 || off * way.length() <= TOUCH { Some(t.clamp(self.low, self.high)) } else { None }
    }

    fn nearest(&self, p: Vec3, from: f64) -> f64 {
        match self.curve {
            Curve::Spline(_) => self.net.nearest_from(p, from),
            Curve::Line { .. } => self.curve.nearest(p),
            _ => angle_near(self.curve.nearest(p), from),
        }
    }
}

/// Pieces that lie on the other side, in order and joined where one follows the other.
fn joined(mut along: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    along.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut result: Vec<(f64, f64)> = Vec::new();
    for (from, to) in along {
        match result.last_mut() {
            Some(last) if from <= last.1 + 1e-9 * (1.0 + from.abs()) => last.1 = last.1.max(to),
            _ => result.push((from, to)),
        }
    }
    result
}

/// Moves both ends of each piece as far out as the curve stays `on` the other side: the cells stop a little before.
fn to_ends(thread: &Thread, along: Vec<(f64, f64)>, on: &dyn Fn(f64) -> bool) -> Vec<(f64, f64)> {
    let end = |from: f64, limit: f64| {
        let speed = thread.curve.derivatives(from)[1].length();
        let mut step = (limit - from).signum() * TOUCH / speed;
        let (mut last, mut next) = (from, from);
        while next != limit && on(next) {
            last = next;
            next = if step.abs() < (limit - last).abs() { last + step } else { limit };
            step *= 2.0;
        }
        if on(next) {
            return next;
        }
        for _ in 0..40 {
            let middle = (last + next) * 0.5;
            if on(middle) { last = middle } else { next = middle }
        }
        last
    };
    joined(along.into_iter().map(|(from, to)| (end(from, thread.low), end(to, thread.high))).collect())
}

pub(super) fn thread_and_side(thread: &Thread, side: &Side) -> Result<Common<Hit>, &'static str> {
    let mut threads = Cells::of_curve(&thread.net);
    let (net, mut cells) = side.cells();
    let mut hits: Vec<Hit> = Vec::new();
    let mut along: Vec<(f64, f64)> = Vec::new();
    let mut settled = |pair: &Pair| {
        let (cell, patch) = (pair.a.0.get(pair.a.1), pair.b.0.get(pair.b.1));
        let t = thread.of_net(pair.a.0.middle(pair.a.1).0);
        let (u, v) = pair.b.0.middle(pair.b.1);
        let start = side.of_net(&net, u, v);
        let in_both = |p: Vec3| holds(cell, p, TOUCH) && holds(patch, p, TOUCH);
        if pair.simple {
            if let Some(hit) = through(thread, side, t, start, 4.0 * pair.size)
                && in_both(hit.point)
            {
                hits.push(hit);
                return true;
            }
            return pair.size < 3e-5;
        }
        if hits.iter().any(|hit| hit.touches && in_both(hit.point)) && pair.size < 1e-3 {
            return true;
        }
        // What the cuts of a few rounds have in common is looked at once
        if !pair.calm || (!pair.depth.is_multiple_of(3) && pair.size >= 3e-5) {
            return false;
        }
        let window = pair.a.0.window(pair.a.1);
        let (from, to) = (thread.of_net(window[0]), thread.of_net(window[1]));
        if lies_on(
            &|share| thread.curve.point(from + (to - from) * share),
            &|p, last| side.foot(p, last),
            start,
            &|place, p| {
                let d = side.surface.derivatives(place.0, place.1);
                (d.point - p).length() <= TOUCH && side.in_window(place, &d, TOUCH)
            },
        ) {
            along.push((from, to));
            return true;
        }
        if let Some(hit) = touching(thread, side, t, start, 4.0 * pair.size)
            && in_both(hit.point)
            && hits.iter().all(|other| (other.point - hit.point).length() > TOUCH)
        {
            hits.push(hit);
        }
        pair.size < 3e-5
    };
    // 0 where the curve runs along the surface
    let angle = |along: Vec3, normal: Vec3| along.dot(normal).abs().min(1.0).asin();
    each(&mut threads, &mut cells, &angle, TOUCH, MOST, &mut settled)?;
    let on = |t: f64| {
        let p = thread.curve.point(t);
        let place = side.find(p);
        let d = side.surface.derivatives(place.0, place.1);
        (d.point - p).length() <= TOUCH && side.in_window(place, &d, TOUCH)
    };
    let mut along = to_ends(thread, joined(along), &on);
    // Around a place where the curve only touches, it stays on the surface for a little
    along.retain(|&(from, to)| {
        let points: Vec<Vec3> = (0..=4).map(|i| thread.curve.point(from + (to - from) * i as f64 / 4.0)).collect();
        let whole = from <= thread.low && to >= thread.high;
        if whole || points.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum::<f64>() > SHORT {
            return true;
        }
        let place = side.find(points[2]);
        let Some(hit) = touching(thread, side, (from + to) * 0.5, place, SHORT) else {
            return true;
        };
        hits.push(hit);
        false
    });
    hits.retain(|hit| along.iter().all(|&(from, to)| !on_piece(thread.curve, (from, to), hit.t, hit.point)));
    hits.sort_by(|a, b| a.touches.cmp(&b.touches).then(a.t.total_cmp(&b.t)));
    let mut places: Vec<Hit> = Vec::new();
    for hit in hits {
        if places.iter().all(|other| (other.point - hit.point).length() > TOUCH) {
            places.push(hit);
        }
    }
    // A curve that runs nearly along the surface and ends on it
    for t in [thread.low, thread.high] {
        let point = thread.curve.point(t);
        let (u, v) = side.find(point);
        let near = |other: &Hit| (other.point - point).length() <= 10.0 * TOUCH;
        if on(t) && !places.iter().any(near) && !along.iter().any(|&piece| on_piece(thread.curve, piece, t, point)) {
            places.push(Hit { t, u, v, point, touches: true });
        }
    }
    places.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(Common { places, along })
}

/// Is the place in a piece that lies on the other side, or at its end?
fn on_piece(curve: &Curve, (from, to): (f64, f64), t: f64, point: Vec3) -> bool {
    (t >= from && t <= to) || [from, to].iter().any(|&end| (curve.point(end) - point).length() <= 10.0 * TOUCH)
}

/// Do seven points, evenly spread, all lie on the other side? `foot` goes from one to the next.
fn lies_on<T: Copy>(
    point: &dyn Fn(f64) -> Vec3,
    foot: &dyn Fn(Vec3, T) -> T,
    start: T,
    on: &dyn Fn(T, Vec3) -> bool,
) -> bool {
    let mut last = foot(point(0.5), start);
    if !on(last, point(0.5)) {
        return false;
    }
    (0..7).all(|i| {
        let p = point(i as f64 / 6.0);
        last = foot(p, last);
        on(last, p)
    })
}

/// Newton's method for a place where the curve goes through the surface.
fn through(thread: &Thread, side: &Side, t: f64, start: (f64, f64), far: f64) -> Option<Hit> {
    let (curve_part, part) = (thread.part(t), side.part(start));
    let (mut t, mut place) = (t, start);
    let mut last = f64::INFINITY;
    for round in 0..40 {
        let [point, way, _] = thread.at(t, curve_part);
        let d = side.at(place, &part);
        let normal = d.u.cross(d.v).unit()?;
        let gap = d.point - point;
        let slope = normal.dot(way);
        if slope.abs() < 1e-13 * way.length() || slope == 0.0 {
            return None;
        }
        let step = normal.dot(gap) / slope;
        place = side.step(place, &d, &part, way * step - gap, false)?;
        t += step;
        let size = (way * step).length().max(gap.length());
        if !size.is_finite() || size > 4.0 * far + 1.0 {
            return None;
        }
        let rounding = 1e-14 * (1.0 + point.length());
        if size <= rounding || (round > 2 && size <= 1e4 * rounding && size >= 0.5 * last) {
            let t = thread.inside(t, way)?;
            let point = thread.curve.point(t);
            let d = side.at(place, &part);
            if (d.point - point).length() > 2.0 * TOUCH || !side.in_part(place, &part) {
                return None;
            }
            return Some(Hit { t, u: place.0, v: place.1, point, touches: false });
        }
        last = size;
    }
    None
}

/// Newton's method for a place where the curve runs along the surface, no farther from it than `TOUCH`.
fn touching(thread: &Thread, side: &Side, t: f64, start: (f64, f64), far: f64) -> Option<Hit> {
    let part = thread.part(t);
    let first = thread.curve.point(t);
    let (mut t, mut place) = (t, start);
    for _ in 0..40 {
        let [point, way, bend] = thread.at(t, part);
        place = side.foot(point, place);
        let d = side.surface.derivatives(place.0, place.1);
        let normal = d.u.cross(d.v).unit()?;
        let (along_u, along_v) = steps(&d, way)?;
        let second = d.uu * (along_u * along_u) + d.uv * (2.0 * along_u * along_v) + d.vv * (along_v * along_v);
        let curved = (bend - second).dot(normal);
        let slope = way.dot(normal);
        let step = if slope == 0.0 { 0.0 } else { -slope / curved };
        if !step.is_finite() || (point - first).length() > far || step.abs() * way.length() > 4.0 * far {
            return None;
        }
        // Too far apart to come together where the way leads: a smaller cell looks again
        if (d.point - point).length() > 4.0 * (slope * step).abs() + TOUCH {
            return None;
        }
        t += step;
        if step.abs() * way.length() <= 1e-9 {
            let t = thread.inside(t, way)?;
            let point = thread.curve.point(t);
            place = side.foot(point, place);
            let d = side.surface.derivatives(place.0, place.1);
            if (d.point - point).length() > TOUCH || !side.in_window(place, &d, TOUCH) {
                return None;
            }
            return Some(Hit { t, u: place.0, v: place.1, point, touches: true });
        }
    }
    None
}

pub(super) fn thread_and_thread(one: &Thread, two: &Thread) -> Result<Common<Meeting>, &'static str> {
    let (mut ones, mut twos) = (Cells::of_curve(&one.net), Cells::of_curve(&two.net));
    let mut places: Vec<Meeting> = Vec::new();
    let mut along: Vec<(f64, f64)> = Vec::new();
    let mut in_a_row = 0;
    let mut settled = |pair: &Pair| {
        if in_a_row > MOST_IN_A_ROW {
            return true;
        }
        let (cell, other) = (pair.a.0.get(pair.a.1), pair.b.0.get(pair.b.1));
        let t = one.of_net(pair.a.0.middle(pair.a.1).0);
        let s = two.of_net(pair.b.0.middle(pair.b.1).0);
        let in_both = |p: Vec3| holds(cell, p, TOUCH) && holds(other, p, TOUCH);
        if !pair.simple {
            if places.iter().any(|place| place.touches && in_both(place.point)) && pair.size < 1e-3 {
                return true;
            }
            if !pair.calm {
                return false;
            }
            let window = pair.a.0.window(pair.a.1);
            let (from, to) = (one.of_net(window[0]), one.of_net(window[1]));
            if lies_on(
                &|share| one.curve.point(from + (to - from) * share),
                &|p, last| two.nearest(p, last),
                s,
                &|s, p| {
                    (two.curve.point(s) - p).length() <= TOUCH && two.inside(s, two.curve.derivatives(s)[1]).is_some()
                },
            ) {
                along.push((from, to));
                return true;
            }
        }
        let look = if pair.simple { meeting } else { side_by_side };
        if let Some(place) = look(one, two, t, s, 4.0 * pair.size)
            && in_both(place.point)
        {
            if places.iter().all(|other| (other.point - place.point).length() > TOUCH) {
                let beside = |other: &Meeting| other.touches && (other.point - place.point).length() < SHORT;
                in_a_row += usize::from(place.touches && places.iter().any(beside));
                places.push(place);
            }
            if pair.simple {
                return true;
            }
        }
        pair.size < 3e-5
    };
    let angle = |a: Vec3, b: Vec3| a.cross(b).length().min(1.0).asin();
    each(&mut ones, &mut twos, &angle, TOUCH, MOST_OF_CURVES, &mut settled)?;
    if in_a_row > MOST_IN_A_ROW {
        return Err(TOO_CLOSE);
    }
    let on = |t: f64| {
        let p = one.curve.point(t);
        (two.net.point(two.net.nearest(p)) - p).length() <= TOUCH
    };
    let mut along = to_ends(one, joined(along), &on);
    along.retain(|&(from, to)| {
        let points: Vec<Vec3> = (0..=4).map(|i| one.curve.point(from + (to - from) * i as f64 / 4.0)).collect();
        let whole = from <= one.low && to >= one.high;
        if whole || points.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum::<f64>() > SHORT {
            return true;
        }
        let near = two.of_net(two.net.nearest(points[2]));
        // Where they only touch, or cross at a small angle
        let middle = (from + to) * 0.5;
        let place = side_by_side(one, two, middle, near, SHORT).or_else(|| meeting(one, two, middle, near, SHORT));
        let Some(place) = place else {
            return true;
        };
        if places.iter().all(|other| (other.point - place.point).length() > TOUCH) {
            places.push(place);
        }
        false
    });
    places.retain(|place| along.iter().all(|&(from, to)| !on_piece(one.curve, (from, to), place.t, place.point)));
    // Curves that run nearly along each other to an end
    let first = |t: f64| (t, two.of_net(two.net.nearest(one.curve.point(t))));
    let second = |s: f64| (one.of_net(one.net.nearest(two.curve.point(s))), s);
    for (t, other_t) in [first(one.low), first(one.high), second(two.low), second(two.high)] {
        let (point, other) = (one.curve.point(t), two.curve.point(other_t));
        let near = |place: &Meeting| (place.point - point).length() <= 10.0 * TOUCH;
        if (point - other).length() <= TOUCH
            && !places.iter().any(near)
            && !along.iter().any(|&piece| on_piece(one.curve, piece, t, point))
        {
            places.push(Meeting { t, other_t, point: (point + other) * 0.5, touches: true });
        }
    }
    places.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(Common { places, along })
}

/// Newton's method for a place where two curves cross, no farther apart than `TOUCH`.
fn meeting(one: &Thread, two: &Thread, t: f64, s: f64, far: f64) -> Option<Meeting> {
    let (part_t, part_s) = (one.part(t), two.part(s));
    let (mut t, mut s) = (t, s);
    for _ in 0..60 {
        let (a, b) = (one.at(t, part_t), two.at(s, part_s));
        let gap = a[0] - b[0];
        let slope = (gap.dot(a[1]), -gap.dot(b[1]));
        let square = (a[1].dot(a[1]), -a[1].dot(b[1]), b[1].dot(b[1]));
        let det = square.0 * square.2 - square.1 * square.1;
        if det == 0.0 {
            return None;
        }
        let step_t = -(slope.0 * square.2 - slope.1 * square.1) / det;
        let step_s = -(slope.1 * square.0 - slope.0 * square.1) / det;
        let size = (a[1] * step_t).length().max((b[1] * step_s).length());
        if !size.is_finite() || size > 4.0 * far + 1.0 {
            return None;
        }
        (t, s) = (t + step_t, s + step_s);
        // The smaller the angle, the farther rounding moves the place
        let sine = (det / (square.0 * square.2)).sqrt();
        if size <= 1e-11 + a[0].length() * (1e-14 + 1e-15 / sine) {
            let (t, s) = (one.inside(t, a[1])?, two.inside(s, b[1])?);
            let (p, q) = (one.curve.point(t), two.curve.point(s));
            return if (p - q).length() <= TOUCH {
                Some(Meeting { t, other_t: s, point: (p + q) * 0.5, touches: false })
            } else {
                None
            };
        }
    }
    None
}

/// Newton's method for the place where two curves run in the same direction, no farther apart than `TOUCH`.
fn side_by_side(one: &Thread, two: &Thread, t: f64, s: f64, far: f64) -> Option<Meeting> {
    let part = one.part(t);
    let first = one.curve.point(t);
    let (mut t, mut s) = (t, s);
    for _ in 0..40 {
        let a = one.at(t, part);
        s = two.nearest(a[0], s);
        let b = two.at(s, two.part(s));
        let along = b[1].unit()?;
        let across = |way: Vec3| way - along * way.dot(along);
        let rate = a[1].dot(along) / b[1].length();
        let (off, turn) = (across(a[1]), across(a[2] - b[2] * (rate * rate)));
        let step = if off == Vec3::ZERO { 0.0 } else { -off.dot(turn) / turn.dot(turn) };
        let size = step.abs() * a[1].length();
        if !step.is_finite() || (a[0] - first).length() > far || size > 4.0 * far {
            return None;
        }
        // Too far apart to come together where the way leads: a smaller cell looks again
        if (a[0] - b[0]).length() > 4.0 * off.length() * step.abs() + TOUCH {
            return None;
        }
        t += step;
        if size <= 1e-9 {
            let t = one.inside(t, a[1])?;
            let p = one.curve.point(t);
            let s = two.inside(two.nearest(p, s), b[1])?;
            let q = two.curve.point(s);
            let level = across(one.curve.derivatives(t)[1]).length() <= 1e-3 * a[1].length();
            return if level && (p - q).length() <= TOUCH {
                Some(Meeting { t, other_t: s, point: (p + q) * 0.5, touches: true })
            } else {
                None
            };
        }
    }
    None
}
