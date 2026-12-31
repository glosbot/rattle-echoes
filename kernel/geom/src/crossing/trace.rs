// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Follows the crossing line of two surfaces from place to place.

use super::area::{GRAZE, LEVEL, Side, TOUCH};
use super::meet::{Closest, Parts, Place, Third, closest, direction, place, steps};
use crate::Spline;
use num::Vec3;

/// A place of a line that was followed, with the direction in which the line comes to it and in which it goes on. They
/// differ only at a kink of one of the surfaces.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub place: Place,
    /// The same place in the parameters with which the line goes on: across the seam of a closed spline surface they
    /// start again.
    pub onward: Place,
    pub before: Vec3,
    pub after: Vec3,
    /// The sine of the angle between the surfaces.
    pub sine: f64,
}

impl Node {
    fn smooth(place: Place, way: Vec3, sine: f64) -> Node {
        Node { place, onward: place, before: way, after: way, sine }
    }

    /// The same node on the line walked the other way.
    fn turned(self) -> Node {
        Node { place: self.onward, onward: self.place, before: -self.after, after: -self.before, sine: self.sine }
    }
}

#[derive(Clone, Debug)]
pub struct Line {
    pub nodes: Vec<Node>,
    /// The last node is the first one again.
    pub closed: bool,
}

/// Why a line ends.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    Closed,
    Border,
    /// The surfaces touch here.
    Touch,
    /// Newton's method found no next place.
    Lost,
}

/// How one looks for the point of a line that is nearest to a guess: the guess, a direction, a place close by, and how
/// far away the answer may be.
type Pull<'a> = &'a dyn Fn(Vec3, Vec3, &Place, f64) -> Option<Place>;

/// The point at `share` of the way from one node to the next on the curve of degree 3 between them, and its direction.
pub fn between(from: &Node, to: &Node, share: f64) -> (Vec3, Vec3) {
    let length = step_length(from, to);
    let (p, q) = (from.place.point, to.place.point);
    let (a, b) = (from.after * length, to.before * length);
    let (s, r) = (share, 1.0 - share);
    let point = p * (r * r * (1.0 + 2.0 * s)) + a * (s * r * r) + q * (s * s * (3.0 - 2.0 * s)) - b * (s * s * r);
    let way = (q - p) * (6.0 * s * r) + a * (r * (1.0 - 3.0 * s)) + b * (s * (3.0 * s - 2.0));
    (point, way)
}

/// The length of the curve between two nodes, nearly.
fn step_length(from: &Node, to: &Node) -> f64 {
    let chord = to.place.point - from.place.point;
    let turn = (from.after - to.before).length();
    chord.length() * (1.0 + turn * turn / 24.0)
}

fn halfway(a: &Place, b: &Place, share: f64) -> Place {
    let mix = |a: (f64, f64), b: (f64, f64)| (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
    Place { point: a.point + (b.point - a.point) * share, a: mix(a.a, b.a), b: mix(a.b, b.b) }
}

/// The largest distance of the curve between two nodes from the true line. `None` where that is not found.
fn error(from: &Node, to: &Node, pull: Pull) -> Option<f64> {
    let chord = (to.place.point - from.place.point).length();
    let mut worst = 0.0f64;
    for share in [0.25, 0.5, 0.75] {
        let (point, way) = between(from, to, share);
        let true_one = pull(point, way.unit()?, &halfway(&from.onward, &to.place, share), chord)?;
        worst = worst.max((true_one.point - point).length());
    }
    Some(worst)
}

pub struct Tracer<'a> {
    pub sides: (&'a Side<'a>, &'a Side<'a>),
    pub tolerance: f64,
    /// The size of the whole, the longest step.
    pub size: f64,
    /// Single places where the surfaces touch. Lines end there.
    pub stops: Vec<Closest>,
}

impl Tracer<'_> {
    /// The whole line through a place, along n_A x n_B. The second value tells whether an end is not certain.
    pub fn line(&self, seed: &Place) -> Option<(Line, Option<Vec3>)> {
        let Some((mut nodes, end)) = self.follow(seed, 1.0) else {
            // The areas end here in this direction
            let (back, end) = self.follow(seed, -1.0)?;
            let lost = if end == End::Lost { back.last().map(|node| node.place.point) } else { None };
            let nodes: Vec<Node> = back.into_iter().rev().map(Node::turned).collect();
            return if nodes.len() < 2 { None } else { Some((Line { nodes, closed: false }, lost)) };
        };
        if end == End::Closed {
            return Some((Line { nodes, closed: true }, None));
        }
        let mut lost = if end == End::Lost { nodes.last().map(|node| node.place.point) } else { None };
        if let Some((back, end)) = self.follow(seed, -1.0) {
            if end == End::Lost {
                lost = lost.or(back.last().map(|node| node.place.point));
            }
            let mut all: Vec<Node> = back.into_iter().rev().map(|node| node.turned()).collect();
            if let (Some(last), Some(first)) = (all.pop(), nodes.first_mut()) {
                first.before = last.before;
                first.place = last.place;
            }
            all.append(&mut nodes);
            nodes = all;
        }
        if nodes.len() < 2 { None } else { Some((Line { nodes, closed: false }, lost)) }
    }

    /// From the seed in one direction. Angles run on.
    fn follow(&self, seed: &Place, sign: f64) -> Option<(Vec<Node>, End)> {
        let (mut here, mut parts, mut way, mut sine) = self.ahead(seed, sign)?;
        let mut nodes = vec![Node::smooth(here, way, sine)];
        let mut step = (0.02 * self.size).min(0.3 / self.bend(&parts, &here, way).length().max(1e-9));
        for _ in 0..100_000 {
            let now = Node::smooth(here, way, sine);
            if let Some((last, fits)) = self.stop_ahead(&now, &parts, step) {
                if fits {
                    nodes.push(last);
                    return Some((nodes, End::Touch));
                }
                step = step.min(0.5 * (last.place.point - here.point).length());
            }
            let Some((next, on_border, used)) = self.step(&now, &parts, sign, step) else {
                let end = match () {
                    _ if sine < 1e-4 => End::Touch,
                    _ if self.leads_out(&here, &parts, way) => End::Border,
                    _ => End::Lost,
                };
                return Some((nodes, end));
            };
            step = used;
            let first = nodes[0];
            if let Some(last) = self.closes(&first, &now, &next, &parts) {
                nodes.push(last);
                return Some((nodes, End::Closed));
            }
            nodes.push(next);
            (here, way, sine) = (next.place, next.after, next.sine);
            if on_border {
                let Some(more) = self.ahead(&here, sign) else {
                    return Some((nodes, End::Border));
                };
                (here, parts, way, sine) = more;
                let count = nodes.len();
                nodes[count - 1].after = way;
                nodes[count - 1].onward = here;
            }
        }
        Some((nodes, End::Lost))
    }

    /// The next node, whether it lies on a border of the parts, and the step to try after it.
    fn step(&self, now: &Node, parts: &Parts, sign: f64, step: f64) -> Option<(Node, bool, f64)> {
        let (sides, here, way) = (self.sides, &now.place, now.after);
        let bend = self.bend(parts, here, way);
        let mut step = step.min(0.5 * self.size).min(0.6 / bend.length().max(1e-9));
        let pull =
            |point: Vec3, way: Vec3, start: &Place, far: f64| place(sides, parts, start, Third::Plane(point, way), far);
        while step > 1e-9 * (1.0 + self.size) {
            let shorter = |factor: f64| step * factor;
            let guess = here.point + way * step + bend * (0.5 * step * step);
            let Some(start) = self.moved(here, parts, way * step) else {
                step = shorter(0.25);
                continue;
            };
            let Some(mut next) = pull(guess, way, &Place { point: guess, ..start }, step) else {
                step = shorter(0.25);
                continue;
            };
            let mut on_border = false;
            if !self.within(&next, parts) {
                match self.border(here, &next, parts, way, step) {
                    Some(place) => (next, on_border) = (place, true),
                    None => {
                        step = shorter(0.5);
                        continue;
                    }
                }
            }
            let length = (next.point - here.point).length();
            let Some((line, sine)) = direction(sides, parts, &next) else {
                step = shorter(0.25);
                continue;
            };
            let line = line * sign;
            let node = Node::smooth(next, line, sine);
            if line.dot(way) < 0.9 {
                step = shorter(0.5).min(0.7 * length);
                continue;
            }
            // Too short for the check to say anything
            if length < 1e-7 {
                return Some((node, on_border, step.max(1e-6)));
            }
            let Some(error) = error(now, &node, &pull) else {
                step = shorter(0.4).min(0.7 * length);
                continue;
            };
            let factor = (0.9 * (0.5 * self.tolerance / error.max(1e-300)).powf(0.25)).clamp(0.2, 2.5);
            if error > 0.5 * self.tolerance {
                step = (factor.min(0.8) * length).min(shorter(0.8));
                continue;
            }
            return Some((node, on_border, if on_border { step } else { length * factor.max(0.5) }));
        }
        None
    }

    /// The curvature of the line, as a vector.
    fn bend(&self, parts: &Parts, here: &Place, way: Vec3) -> Vec3 {
        let (da, db) = (self.sides.0.at(here.a, &parts.0), self.sides.1.at(here.b, &parts.1));
        let second = |d: &crate::Derivatives| {
            let normal = d.u.cross(d.v).unit()?;
            let (u, v) = steps(d, way)?;
            Some((normal, (d.uu * (u * u) + d.uv * (2.0 * u * v) + d.vv * (v * v)).dot(normal)))
        };
        let (Some((na, ka)), Some((nb, kb))) = (second(&da), second(&db)) else {
            return Vec3::ZERO;
        };
        let det = na.dot(nb.cross(way));
        let bend = (nb.cross(way) * ka + way.cross(na) * kb) / det;
        if bend.length().is_finite() { bend } else { Vec3::ZERO }
    }

    fn moved(&self, here: &Place, parts: &Parts, way: Vec3) -> Option<Place> {
        let a = self.sides.0.step(here.a, &self.sides.0.at(here.a, &parts.0), &parts.0, way, true)?;
        let b = self.sides.1.step(here.b, &self.sides.1.at(here.b, &parts.1), &parts.1, way, true)?;
        Some(Place { point: here.point + way, a, b })
    }

    /// Which of the borders of the parts a place lies outside of: of A or B, of u or v, and the parameter there.
    fn outside(&self, place: &Place, parts: &Parts) -> Vec<Third> {
        let mut result = Vec::new();
        for (of_a, side, at, part) in
            [(true, self.sides.0, place.a, &parts.0), (false, self.sides.1, place.b, &parts.1)]
        {
            let d = side.at(at, part);
            for (u, t, low, high, way) in [(true, at.0, part[0], part[1], d.u), (false, at.1, part[2], part[3], d.v)] {
                let window = if u { (side.window[0], side.window[1]) } else { (side.window[2], side.window[3]) };
                for (value, off) in [(low, low - t), (high, t - high)] {
                    // A line along the border of the area belongs to it
                    let outer = value == window.0 || value == window.1;
                    if off * way.length() > if outer { TOUCH } else { 0.01 * TOUCH } {
                        result.push(Third::Parameter { of_a, u, value });
                    }
                }
            }
        }
        result
    }

    pub fn within(&self, place: &Place, parts: &Parts) -> bool {
        self.outside(place, parts).is_empty()
    }

    /// Is a place already at a border of the areas, or up to `TOUCH` behind it, and does the way lead out there?
    fn leads_out(&self, here: &Place, parts: &Parts, way: Vec3) -> bool {
        [(self.sides.0, here.a, &parts.0), (self.sides.1, here.b, &parts.1)].into_iter().any(|(side, at, part)| {
            let Some((u, v)) = steps(&side.at(at, part), way) else {
                return false;
            };
            let [a, b, c, d] = side.window;
            let out = |t: f64, low: f64, high: f64, rate: f64| t <= low && rate < 0.0 || t >= high && rate > 0.0;
            !side.around[0] && !side.endless[0] && out(at.0, a, b, u)
                || !side.around[1] && !side.endless[1] && out(at.1, c, d, v)
        })
    }

    /// Where the way from one place to the next first meets a border.
    fn border(&self, here: &Place, next: &Place, parts: &Parts, way: Vec3, step: f64) -> Option<Place> {
        let mut best: Option<Place> = None;
        for third in self.outside(next, parts) {
            for share in [0.5, 0.1, 0.9] {
                let start = halfway(here, next, share);
                let Some(found) = place(self.sides, parts, &start, third, 1.5 * step) else {
                    continue;
                };
                let along = (found.point - here.point).dot(way);
                if along > 1e-9
                    && self.within(&found, parts)
                    && best.is_none_or(|best| along < (best.point - here.point).dot(way))
                {
                    best = Some(found);
                }
                break;
            }
        }
        best
    }

    /// The parts of both surfaces into which the line goes on from a place, that place in their parameters, the
    /// direction and the sine of the angle. `None` where the areas end.
    pub fn ahead(&self, place: &Place, sign: f64) -> Option<(Place, Parts, Vec3, f64)> {
        let (a, b) = (choices(self.sides.0, place.a), choices(self.sides.1, place.b));
        for limit in [1e-9, 1e-6] {
            for (at_a, part_a) in &a {
                for (at_b, part_b) in &b {
                    let parts = (*part_a, *part_b);
                    let place = Place { a: *at_a, b: *at_b, ..*place };
                    let Some((line, sine)) = direction(self.sides, &parts, &place) else {
                        continue;
                    };
                    let way = line * sign;
                    let leads_in = |side: &Side, at: (f64, f64), part: &[f64; 4]| {
                        let d = side.at(at, part);
                        let Some((u, v)) = steps(&d, way) else {
                            return false;
                        };
                        let fits = |t: f64, low: f64, high: f64, rate: f64| {
                            (t > low || rate >= -limit) && (t < high || rate <= limit)
                        };
                        fits(at.0, part[0], part[1], u * d.u.length()) && fits(at.1, part[2], part[3], v * d.v.length())
                    };
                    if leads_in(self.sides.0, *at_a, part_a) && leads_in(self.sides.1, *at_b, part_b) {
                        return Some((place, parts, way, sine));
                    }
                }
            }
        }
        None
    }

    /// Does the step from `now` to `next` come back to the first node? Then that is its end.
    fn closes(&self, first: &Node, now: &Node, next: &Node, parts: &Parts) -> Option<Node> {
        let chord = next.place.point - now.place.point;
        let length = chord.length();
        let to_first = first.place.point - now.place.point;
        // In millimetres, because the first node can lie just behind a seam
        let ahead = to_first.dot(chord) / length;
        if !(ahead > 1e-9 && ahead <= length + 1e-9)
            || to_first.length() > 1.5 * length
            || first.after.dot(now.after) < 0.0
        {
            return None;
        }
        let there = if ahead > length - 1e-9 {
            next.place
        } else {
            let start = halfway(&now.onward, &next.place, ahead / length);
            place(self.sides, parts, &start, Third::Plane(first.place.point, first.after), length)?
        };
        // A first node from a border can lie up to `TOUCH` beside the line, which then passes it by: what counts is the
        // place of the line there
        let limit = 1e-8 + 1e-3 * self.tolerance.min(1e-4);
        let is_back = |p: Vec3| (there.point - p).length() <= limit;
        let on_the_line = || {
            let parts = (self.sides.0.part(first.onward.a), self.sides.1.part(first.onward.b));
            place(self.sides, &parts, &first.onward, Third::Plane(first.place.point, first.after), self.tolerance)
        };
        if !is_back(first.place.point) && !on_the_line().is_some_and(|place| is_back(place.point)) {
            return None;
        }
        Some(Node { place: Place { point: first.place.point, ..there }, before: first.after, ..*first })
    }

    /// A place not far ahead where the surfaces touch: the last node of the line, and whether the way there is good.
    fn stop_ahead(&self, now: &Node, parts: &Parts, step: f64) -> Option<(Node, bool)> {
        let near = |stop: &&Closest| {
            let to = stop.place.point - now.place.point;
            to.length() < 1.5 * step && to.dot(now.after) > 0.8 * to.length() && to.length() > 1e-9
        };
        let stop = self.stops.iter().filter(near).min_by(|a, b| {
            let far = |stop: &Closest| (stop.place.point - now.place.point).length();
            far(a).total_cmp(&far(b))
        })?;
        // On the line the distance k1 x² + k2 y² stays 0
        let [k1, k2] = stop.bends;
        let tilt = (-k2 / k1).max(0.0).sqrt();
        let ways = [stop.ways[1] + stop.ways[0] * tilt, stop.ways[1] - stop.ways[0] * tilt];
        let way = ways
            .into_iter()
            .flat_map(|way| [way, -way])
            .filter_map(|way| way.unit())
            .max_by(|a, b| a.dot(now.after).total_cmp(&b.dot(now.after)))?;
        let near = |side: &Side, at: (f64, f64), other: (f64, f64)| side.near(at, other);
        let place_there = Place {
            point: stop.place.point,
            a: near(self.sides.0, stop.place.a, now.place.a),
            b: near(self.sides.1, stop.place.b, now.place.b),
        };
        let last = Node::smooth(place_there, way, 0.0);
        let pull = |point: Vec3, way: Vec3, start: &Place, far: f64| {
            place(self.sides, parts, start, Third::Plane(point, way), far)
        };
        let short = (stop.place.point - now.place.point).length() < 1e-4;
        let fits = way.dot(now.after) > 0.9
            && (short || error(now, &last, &pull).is_some_and(|error| error <= 0.5 * self.tolerance));
        Some((last, fits))
    }

    /// Where a place of the crossing lies on a line: the number of the step and the share of it.
    pub fn find(&self, line: &Line, q: &Place) -> Option<(usize, f64)> {
        for (i, pair) in line.nodes.windows(2).enumerate() {
            let (p, r) = (pair[0].place.point, pair[1].place.point);
            let (chord, to) = (r - p, q.point - p);
            let length = chord.length();
            if (to - chord * 0.5).length() > 0.6 * length + 2.0 * self.tolerance || length == 0.0 {
                continue;
            }
            let share = (to.dot(chord) / (length * length)).clamp(0.0, 1.0);
            let (point, way) = between(&pair[0], &pair[1], share);
            let off = (point - q.point).length();
            if off <= 1e-7 {
                return Some((i, share));
            }
            if off > 2.0 * self.tolerance + 0.05 * length {
                continue;
            }
            let start = halfway(&pair[0].onward, &pair[1].place, share);
            let parts = (self.sides.0.part(start.a), self.sides.1.part(start.b));
            let Some(way) = way.unit() else { continue };
            let Some(there) = place(self.sides, &parts, &start, Third::Plane(q.point, way), length + self.tolerance)
            else {
                continue;
            };
            // A place of a border can lie up to `TOUCH` beside a surface: that moves the line beside it, the more, the
            // smaller the angle is
            let off = (self.sides.0.surface.point(q.a.0, q.a.1) - q.point).length()
                + (self.sides.1.surface.point(q.b.0, q.b.1) - q.point).length();
            let sine = direction(self.sides, &parts, &there).map_or(0.0, |(_, sine)| sine);
            let own = if sine > GRAZE { off / sine } else { 0.0 };
            if (there.point - q.point).length() <= 1e-7 + own {
                return Some((i, share));
            }
        }
        None
    }

    /// The line on which two surfaces touch, through one of its places.
    pub fn touch_line(&self, start: &Closest) -> Line {
        let node = |found: &Closest, way: Vec3| {
            let line = if found.ways[1].dot(way) < 0.0 { -found.ways[1] } else { found.ways[1] };
            Node::smooth(found.place, line, 0.0)
        };
        let pull = |point: Vec3, _: Vec3, start: &Place, far: f64| {
            let on_a = self.sides.0.foot(point, start.a);
            closest(self.sides, &Place { a: on_a, ..*start }, far).map(|found| found.place)
        };
        let first = node(start, start.ways[1]);
        let mut result = vec![first];
        for sign in [1.0, -1.0] {
            let mut nodes = vec![Node { before: first.before * sign, after: first.after * sign, ..first }];
            let mut step = 0.01 * self.size;
            while nodes.len() < 20_000 {
                let now = nodes[nodes.len() - 1];
                if step < 1e-5 {
                    break;
                }
                let guess = now.place.point + now.after * step;
                let on_a = self.sides.0.foot(guess, now.place.a);
                let found = closest(self.sides, &Place { point: guess, a: on_a, b: now.place.b }, step);
                let good =
                    found.filter(|found| self.touches(found) && found.bends[1].abs() <= 1e-3 * found.bends[0].abs());
                let next = good.map(|found| node(&found, now.after));
                let Some(next) = next.filter(|next| next.before.dot(now.after) > 0.9) else {
                    step *= 0.5;
                    continue;
                };
                let error = error(&now, &next, &pull);
                if error.is_none_or(|error| error > 0.5 * self.tolerance) {
                    step *= 0.5;
                    continue;
                }
                let chord = next.place.point - now.place.point;
                let back = first.place.point - now.place.point;
                let along = back.dot(chord) / chord.dot(chord);
                if nodes.len() > 2
                    && along > 0.0
                    && along <= 1.0
                    && (back - chord * along).length() < 0.1 * chord.length()
                {
                    nodes.push(Node { before: first.after * sign, after: first.after * sign, ..first });
                    return Line { nodes, closed: true };
                }
                nodes.push(next);
                step = if error.is_some_and(|error| error < 0.02 * self.tolerance) {
                    (2.0 * step).min(0.25 * self.size)
                } else {
                    step
                };
            }
            if sign > 0.0 {
                result = nodes;
            } else {
                let back = nodes.into_iter().skip(1).rev().map(|node| node.turned());
                result = back.chain(result).collect();
            }
        }
        Line { nodes: result, closed: false }
    }

    /// Do the surfaces touch there, inside both windows?
    pub fn touches(&self, found: &Closest) -> bool {
        let inside = |side: &Side, at: (f64, f64)| {
            let at = side.to_window(at);
            side.in_window(at, &side.surface.derivatives(at.0, at.1), TOUCH)
        };
        found.gap <= TOUCH
            && found.slope <= LEVEL
            && inside(self.sides.0, found.place.a)
            && inside(self.sides.1, found.place.b)
    }

    /// A true place at `share` of a step.
    pub fn within_step(&self, line: &Line, i: usize, share: f64) -> Option<Node> {
        self.beside(line, i, share, between(&line.nodes[i], &line.nodes[i + 1], share).0)
    }

    /// The true place beside a point that lies about at `share` of a step.
    pub fn beside(&self, line: &Line, i: usize, share: f64, point: Vec3) -> Option<Node> {
        let (from, to) = (&line.nodes[i], &line.nodes[i + 1]);
        let way = between(from, to, share).1;
        let start = halfway(&from.onward, &to.place, share);
        let parts = (self.sides.0.part(start.a), self.sides.1.part(start.b));
        let far = (to.place.point - from.place.point).length() + self.tolerance;
        let found = place(self.sides, &parts, &start, Third::Plane(point, way.unit()?), far)?;
        let (line, sine) = direction(self.sides, &parts, &found)?;
        let line = if line.dot(way) < 0.0 { -line } else { line };
        Some(Node::smooth(found, line, sine))
    }
}

/// The smooth parts of a side that begin or end at a place or hold it, with its parameters in them.
fn choices(side: &Side, at: (f64, f64)) -> Vec<((f64, f64), [f64; 4])> {
    let d = side.surface.derivatives(at.0, at.1);
    let one = |k: usize, t: f64, way: Vec3| -> Vec<(f64, f64, f64)> {
        if side.endless[k] {
            return vec![(t, f64::NEG_INFINITY, f64::INFINITY)];
        }
        let breaks = &side.breaks[k];
        let last = breaks.len() - 1;
        let near = breaks.iter().position(|&b| (b - t).abs() * way.length() <= 1e-9);
        let Some(i) = near else {
            let after = breaks.partition_point(|&b| b <= t).clamp(1, last);
            return vec![(t, breaks[after - 1], breaks[after])];
        };
        let mut result = Vec::with_capacity(2);
        if i < last {
            result.push((breaks[i], breaks[i], breaks[i + 1]));
        } else if side.around[k] {
            result.push((breaks[0], breaks[0], breaks[1]));
        }
        if i > 0 {
            result.push((breaks[i], breaks[i - 1], breaks[i]));
        } else if side.around[k] {
            result.push((breaks[last], breaks[last - 1], breaks[last]));
        }
        result
    };
    let mut result = Vec::with_capacity(4);
    let along_v = one(1, at.1, d.v);
    for (u, a, b) in one(0, at.0, d.u) {
        for &(v, c, e) in &along_v {
            result.push(((u, v), [a, b, c, e]));
        }
    }
    result
}

/// A line as one spline of degree 3 whose parameter is nearly the length, and the parameters of its nodes.
pub fn spline(nodes: &[Node]) -> (Spline, Vec<f64>) {
    let mut places = vec![0.0];
    let mut knots = vec![0.0; 4];
    let mut points = vec![nodes[0].place.point];
    for (i, pair) in nodes.windows(2).enumerate() {
        let length = step_length(&pair[0], &pair[1]);
        let end = places[i] + length;
        points.push(pair[0].place.point + pair[0].after * (length / 3.0));
        points.push(pair[1].place.point - pair[1].before * (length / 3.0));
        places.push(end);
        if i + 2 == nodes.len() {
            knots.extend([end; 4]);
            points.push(pair[1].place.point);
        } else if (pair[1].before - pair[1].after).length() > 1e-9 {
            // A corner is a knot three times, with its own point
            knots.extend([end; 3]);
            points.push(pair[1].place.point);
        } else {
            knots.extend([end; 2]);
        }
    }
    (Spline { degree: 3, knots, points, weights: Vec::new() }, places)
}
