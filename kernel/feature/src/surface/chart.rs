// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A flat map of a surface on which curves of the surface are flat curves with the same parameters.
//!
//! The map shows u and v side by side, each in about millimetres. Where the surface comes back to itself the map is cut
//! open along a seam, and the curves with it. The seam runs where it meets the curves clearly or not at all. Where the
//! surface shrinks to a point, a line on the map stands for it. A ball gets poles far from all curves.

use super::parts::tip;
use geom::{Curve, Finder, Frame, Segment, Spline, Surface, angle_near};
use num::{Error, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// How far a curve on the map may lie beside the true one, in millimetres: a hundredth of what `area2d` tells apart.
const NEAR: f64 = 1e-7;
/// Lengths up to this count as none, in millimetres.
const SAME: f64 = 1e-6;
/// So often a step can be halved. Only at a tip or a kink of the surface it happens more than ten times.
const HALVINGS: u32 = 36;

pub(super) struct Chart<'a> {
    pub surface: &'a Surface,
    finder: Option<Finder<'a>>,
    /// Millimetres per unit of u and of v.
    scale: [f64; 2],
    /// After how much u and v come back; 0 where they do not.
    period: [f64; 2],
    /// Where the map is cut open, in u and v, where `open` says that it is.
    seam: [f64; 2],
    open: [bool; 2],
    /// The part of the map that is needed: from and to in u, from and to in v.
    range: [[f64; 2]; 2],
    /// Lines that stand for a point: at which v, or at which u when the flag is set.
    caps: Vec<(bool, f64)>,
}

/// A piece of a curve on the map.
pub(super) struct Drawn {
    pub flat: Segment,
    /// The parameters of the curve in space at the start and the end of `flat`. Between them both grow alike.
    pub from: f64,
    pub to: f64,
}

/// A line on the map that is no curve of the drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Rim {
    /// The cut in u (0) or v (1): on its lower or its upper side.
    Seam(usize, bool),
    /// It is one point of the surface.
    Tip,
}

/// Places along a curve: the parameter, then u and v without jumps.
type Way = Vec<(f64, [f64; 2])>;

impl Drawn {
    /// The parameter of the curve in space that belongs to one of `flat`.
    pub fn back(&self, t: f64) -> f64 {
        let part = (t - self.flat.start) / (self.flat.end - self.flat.start);
        if part == 1.0 { self.to } else { self.from + (self.to - self.from) * part }
    }
}

/// The same ball with its poles far away from these curves.
pub(super) fn turned(surface: &Surface, curves: &[&Segment]) -> Surface {
    let Surface::Sphere { frame, radius } = surface else { return surface.clone() };
    let mut points = Vec::new();
    for curve in curves {
        points
            .extend((0..=32).map(|i| curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / 32.0)));
    }
    // Directions that no design prefers, spread over half a ball
    let ways = (0..60).filter_map(|i| {
        let height = (f64::from(i) + 0.37) / 60.0;
        let (sin, cos) = (2.399963 * f64::from(i) + 0.41).sin_cos();
        let out = (1.0 - height * height).sqrt();
        Vec3::new(out * cos, out * sin, height).unit()
    });
    let far = |way: Vec3| {
        let off = |p: &Vec3| (*p - frame.origin).cross(way).length();
        points.iter().map(off).fold(f64::INFINITY, f64::min)
    };
    let best = ways.map(|way| (far(way), way)).reduce(|best, own| if own.0 > best.0 { own } else { best });
    let frame = best.and_then(|(_, way)| Frame::around(frame.origin, way)).unwrap_or(*frame);
    Surface::Sphere { frame, radius: *radius }
}

impl<'a> Chart<'a> {
    /// A map for the face inside of `borders` and for `cuts` on it. A ball comes from [`turned`].
    pub fn new(surface: &'a Surface, borders: &[&Segment], cuts: &[&Segment]) -> Result<Chart<'a>> {
        let finder = if let Surface::Spline(spline) = surface { Some(spline.finder()) } else { None };
        let period = match surface {
            Surface::Plane { .. } => [0.0; 2],
            Surface::Torus { .. } => [TAU; 2],
            Surface::Spline(spline) => {
                let ((a, b), (c, d)) = (spline.domain_u(), spline.domain_v());
                [if spline.is_closed_u() { b - a } else { 0.0 }, if spline.is_closed_v() { d - c } else { 0.0 }]
            }
            _ => [TAU, 0.0],
        };
        let mut chart = Chart {
            surface,
            finder,
            scale: [1.0; 2],
            period,
            seam: [0.0; 2],
            open: [false; 2],
            range: [[0.0; 2]; 2],
            caps: Vec::new(),
        };
        chart.scale = chart.scales(borders);
        let mut ways: Vec<Way> = Vec::new();
        for curve in borders.iter().chain(cuts) {
            let count = if matches!(curve.curve, Curve::Line { .. }) { 16 } else { 64 };
            let step = |k: i32| curve.start + (curve.end - curve.start) * f64::from(k) / f64::from(count);
            ways.push(chart.way(curve, (0..=count).map(step))?);
        }
        for axis in 0..2 {
            chart.arrange(axis, &ways);
        }
        match surface {
            Surface::Cone { frame, .. } => {
                if let Some(tip) = tip(surface) {
                    chart.caps.push((false, (tip - frame.origin).dot(frame.z)));
                }
            }
            Surface::Sphere { .. } => chart.caps.extend([(false, -FRAC_PI_2), (false, FRAC_PI_2)]),
            Surface::Spline(spline) => {
                let shrinks = |line: Spline| line.points.iter().all(|p| (*p - line.points[0]).length() < SAME);
                let ((a, b), (c, d)) = (spline.domain_u(), spline.domain_v());
                chart.caps.extend([c, d].into_iter().filter(|v| shrinks(spline.line_at_v(*v))).map(|v| (false, v)));
                chart.caps.extend([a, b].into_iter().filter(|u| shrinks(spline.line_at_u(*u))).map(|u| (true, u)));
            }
            _ => {}
        }
        for &(across, at) in &chart.caps {
            let range = &mut chart.range[usize::from(!across)];
            *range = [range[0].min(at), range[1].max(at)];
        }
        Ok(chart)
    }

    fn scales(&self, borders: &[&Segment]) -> [f64; 2] {
        match self.surface {
            Surface::Plane { .. } => [1.0; 2],
            Surface::Cylinder { radius, .. } => [*radius, 1.0],
            Surface::Cone { frame, half_angle, .. } => {
                let ends = borders
                    .iter()
                    .flat_map(|curve| [curve.start, (curve.start + curve.end) / 2.0].map(|t| curve.curve.point(t)));
                let out = |p: Vec3| {
                    let local = frame.local(p);
                    local.x.hypot(local.y)
                };
                [ends.map(out).fold(0.0, f64::max).max(SAME), 1.0 / half_angle.cos()]
            }
            Surface::Sphere { radius, .. } => [*radius; 2],
            Surface::Torus { major, minor, .. } => [major + minor, *minor],
            Surface::Spline(spline) => {
                let ((a, b), (c, d)) = (spline.domain_u(), spline.domain_v());
                let mut size = [0.0f64; 2];
                for i in 0..36 {
                    let at = |k: i32, from: f64, to: f64| from + (to - from) * (f64::from(k) + 0.5) / 6.0;
                    let there = spline.derivatives(at(i / 6, a, b), at(i % 6, c, d));
                    size = [size[0].max(there.u.length()), size[1].max(there.v.length())];
                }
                size.map(|size| size.max(1e-12))
            }
        }
    }

    /// The parameters of a point on the surface, near those of the place before it.
    fn place(&self, p: Vec3, last: Option<[f64; 2]>) -> [f64; 2] {
        let near = last.and_then(|last| {
            let Surface::Spline(spline) = self.surface else { return None };
            let inside = |axis: usize, (low, high): (f64, f64)| {
                let t = last[axis];
                let period = self.period[axis];
                if period > 0.0 { low + (t - low).rem_euclid(period) } else { t.clamp(low, high) }
            };
            let foot = spline.nearest_from(p, inside(0, spline.domain_u()), inside(1, spline.domain_v()));
            (foot.distance.abs() < SAME).then_some(foot)
        });
        let foot = near.unwrap_or_else(|| match &self.finder {
            Some(finder) => finder.nearest(p),
            None => self.surface.nearest(p),
        });
        let mut at = [foot.u, foot.v];
        if let Some(last) = last {
            for axis in 0..2 {
                let period = self.period[axis];
                if period == TAU {
                    at[axis] = angle_near(at[axis], last[axis]);
                } else if period > 0.0 {
                    at[axis] -= ((at[axis] - last[axis]) / period).round() * period;
                }
            }
        }
        at
    }

    /// Whether u or v means nothing here, because the surface has shrunk to a point.
    fn is_tip(&self, at: [f64; 2]) -> bool {
        let there = self.surface.derivatives(at[0], at[1]);
        [there.u, there.v].iter().zip(self.scale).any(|(way, scale)| way.length() < 1e-7 * scale)
    }

    /// The places of a curve at rising or falling parameters, without jumps. At a tip it has the angle of its next place.
    fn way(&self, curve: &Segment, stops: impl Iterator<Item = f64>) -> Result<Way> {
        let mut way: Way = Vec::new();
        for t in stops {
            let p = curve.curve.point(t);
            let last = way.last().map(|(_, at)| *at);
            let mut at = self.place(p, last);
            if self.is_tip(at) {
                let inwards = if t == curve.start { curve.end - t } else { curve.start - t };
                at = self.beside_tip(curve, t, inwards, at, last);
            }
            if !(at[0].is_finite() && at[1].is_finite()) {
                return Err(Error::refused("a curve on a face has no place"));
            }
            way.push((t, at));
        }
        Ok(way)
    }

    /// The place of a tip as a curve comes to it.
    fn beside_tip(&self, curve: &Segment, t: f64, inwards: f64, at: [f64; 2], last: Option<[f64; 2]>) -> [f64; 2] {
        let near = self.place(curve.curve.point(t + inwards * 1e-5), last);
        let there = self.surface.derivatives(at[0], at[1]);
        let mut result = at;
        for (axis, way) in [there.u, there.v].into_iter().enumerate() {
            if way.length() < 1e-7 * self.scale[axis] {
                result[axis] = near[axis];
            }
        }
        result
    }

    /// Chooses the seam of one axis and the range that the map shows.
    fn arrange(&mut self, axis: usize, ways: &[Way]) {
        let period = self.period[axis];
        let values = |way: &Way| -> Vec<f64> { way.iter().map(|(_, at)| at[axis]).collect() };
        let ends = |values: &[f64]| {
            values.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], x| [low.min(*x), high.max(*x)])
        };
        let all: Vec<Vec<f64>> = ways.iter().map(values).collect();
        if period == 0.0 {
            let [low, high] = ends(&all.concat());
            self.range[axis] = if low <= high { [low, high] } else { self.natural(axis) };
            return;
        }
        let wrapped = |x: f64| x.rem_euclid(period);
        // Is there room beside all curves? Each covers a range, also one turn before and one after
        let mut spans: Vec<[f64; 2]> = Vec::new();
        for [low, high] in all.iter().map(|own| ends(own)) {
            let from = wrapped(low);
            spans.extend([-period, 0.0, period].map(|turn| [from + turn, from + turn + high - low]));
        }
        spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut gap: Option<[f64; 2]> = None;
        let mut reach = spans.first().map_or(0.0, |span| span[0]);
        for [from, to] in spans {
            if from > reach && gap.is_none_or(|[a, b]| b - a < from - reach) {
                gap = Some([reach, from]);
            }
            reach = reach.max(to);
        }
        if let Some([from, to]) = gap.filter(|[from, to]| to - from > 1e-3 * period) {
            self.seam[axis] = wrapped((from + to) / 2.0);
        } else {
            // Where curves begin, turn or run along the seam it would touch them
            let mut bad: Vec<f64> = Vec::new();
            for own in &all {
                bad.extend([own[0], own[own.len() - 1]]);
                for k in 1..own.len() - 1 {
                    if (own[k] - own[k - 1]) * (own[k + 1] - own[k]) <= 0.0 {
                        bad.push(own[k]);
                    }
                }
            }
            let mut bad: Vec<f64> = bad.into_iter().map(wrapped).collect();
            bad.sort_by(f64::total_cmp);
            let round = bad.first().map(|first| first + period);
            bad.extend(round);
            let widest = bad.windows(2).max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
            // Not in the middle: there the drawing may be symmetric
            self.seam[axis] = widest.map_or(0.7 * period, |pair| pair[0] + 0.47 * (pair[1] - pair[0]));
        }
        self.open[axis] = true;
        self.range[axis] = [self.seam[axis], self.seam[axis] + period];
    }

    fn natural(&self, axis: usize) -> [f64; 2] {
        match self.surface {
            Surface::Sphere { .. } if axis == 1 => [-FRAC_PI_2, FRAC_PI_2],
            Surface::Spline(spline) => {
                let (low, high) = if axis == 0 { spline.domain_u() } else { spline.domain_v() };
                [low, high]
            }
            _ => [0.0, 0.0],
        }
    }

    /// The seams and tips as lines on the map.
    pub fn rims(&self) -> Vec<(Rim, Segment)> {
        let margin = |axis: usize| if self.open[axis] || self.bounded(axis) { 0.0 } else { 1.0 / self.scale[axis] };
        let [u, v] = [0, 1].map(|axis| {
            let [low, high] = self.range[axis];
            [low - margin(axis), high + margin(axis)]
        });
        let mut rims = Vec::new();
        for (upper, at) in [false, true].into_iter().zip(self.range[0]) {
            if self.open[0] {
                rims.push((Rim::Seam(0, upper), self.line([at, v[0]], [at, v[1]])));
            }
        }
        for (upper, at) in [false, true].into_iter().zip(self.range[1]) {
            if self.open[1] {
                rims.push((Rim::Seam(1, upper), self.line([u[0], at], [u[1], at])));
            }
        }
        for &(across, at) in &self.caps {
            let line = if across { self.line([at, v[0]], [at, v[1]]) } else { self.line([u[0], at], [u[1], at]) };
            rims.push((Rim::Tip, line));
        }
        rims
    }

    /// A ball ends in v at its poles.
    fn bounded(&self, axis: usize) -> bool {
        matches!(self.surface, Surface::Sphere { .. }) && axis == 1
    }

    fn line(&self, from: [f64; 2], to: [f64; 2]) -> Segment {
        let [a, b] = [from, to].map(|at| self.on_map(at));
        let way = b - a;
        let direction = way.unit().unwrap_or(Vec3::X);
        Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: way.length() }
    }

    fn on_map(&self, at: [f64; 2]) -> Vec3 {
        Vec3::new(at[0] * self.scale[0], at[1] * self.scale[1], 0.0)
    }

    /// A curve of the surface on the map, in as many pieces as the seams make of it, from its lower parameter to its
    /// higher one.
    pub fn draw(&self, curve: &Segment) -> Result<Vec<Drawn>> {
        let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
        if let Surface::Plane { frame } = self.surface {
            let back = |v: Vec3| Vec3::new(v.dot(frame.x), v.dot(frame.y), v.dot(frame.z));
            let origin = back(-frame.origin);
            let place = num::Matrix { x: back(Vec3::X), y: back(Vec3::Y), z: back(Vec3::Z), origin };
            let rising = Segment { curve: curve.curve.clone(), start: low, end: high };
            let flat = rising.moved(&place).ok_or_else(|| Error::broken("a plane without a frame"))?;
            return Ok(vec![Drawn { from: low, to: high, flat }]);
        }
        let rising = Segment { curve: curve.curve.clone(), start: low, end: high };
        let mut stops = vec![low];
        match &curve.curve {
            Curve::Line { .. } => {}
            Curve::Spline(spline) => {
                let mut knots: Vec<f64> = spline.knots.iter().copied().filter(|t| *t > low && *t < high).collect();
                knots.dedup();
                stops.extend(knots);
            }
            _ => {
                let count = ((high - low) / 0.4).ceil().max(1.0) as usize;
                stops.extend((1..count).map(|i| low + (high - low) * i as f64 / count as f64));
            }
        }
        stops.push(high);
        // First without jumps from stop to stop, then halved until the cubics fit
        let mut nodes: Vec<Node> = Vec::new();
        let first = self.way(&rising, [low, low + (high - low) * 1e-3].into_iter())?;
        nodes.push(self.node(&rising, low, first[0].1));
        for stop in stops.windows(2) {
            let last = nodes[nodes.len() - 1];
            self.follow(&rising, last, stop[1], HALVINGS, &mut nodes)?;
        }
        let mut result = Vec::new();
        for piece in self.pieces(&rising, &nodes) {
            result.push(self.flat(&piece));
        }
        Ok(result)
    }

    fn node(&self, curve: &Segment, t: f64, at: [f64; 2]) -> Node {
        let there = self.surface.derivatives(at[0], at[1]);
        let way = curve.curve.derivatives(t)[1];
        let (a, b, c) = (there.u.dot(there.u), there.u.dot(there.v), there.v.dot(there.v));
        let (x, y) = (there.u.dot(way), there.v.dot(way));
        let whole = a * c - b * b;
        let slope =
            (whole > 1e-14 * a * c && !self.is_tip(at)).then(|| [(c * x - b * y) / whole, (a * y - b * x) / whole]);
        Node { t, at, slope }
    }

    /// Goes on from a node to a parameter, in steps that a cubic follows.
    fn follow(&self, curve: &Segment, from: Node, to: f64, left: u32, nodes: &mut Vec<Node>) -> Result<()> {
        let width = to - from.t;
        let looks = [0.25, 0.5, 0.75].map(|part| from.t + width * part);
        let mut last = from.at;
        let mut places = [[0.0; 2]; 3];
        for (place, t) in places.iter_mut().zip(looks) {
            last = self.at(curve, t, last);
            *place = last;
        }
        let end = self.node(curve, to, self.at(curve, to, last));
        if !(end.at[0].is_finite() && end.at[1].is_finite()) {
            return Err(Error::refused("a curve on a face has no place"));
        }
        let step = [from, end];
        let far = |t: f64, place: [f64; 2]| {
            let at = between(&step, t);
            ((at[0] - place[0]) * self.scale[0]).hypot((at[1] - place[1]) * self.scale[1])
        };
        // A step over a half of the surface could have gone around the other side
        let short = (0..2)
            .all(|axis| self.period[axis] == 0.0 || (end.at[axis] - from.at[axis]).abs() < 0.3 * self.period[axis]);
        let off = looks.iter().zip(places).map(|(t, place)| far(*t, place)).fold(0.0, f64::max);
        let long = far(from.t, end.at);
        if left == 0 || (short && (off <= NEAR || long <= 10.0 * NEAR)) {
            nodes.push(end);
            return Ok(());
        }
        let middle = from.t + width / 2.0;
        self.follow(curve, from, middle, left - 1, nodes)?;
        let last = nodes[nodes.len() - 1];
        self.follow(curve, last, to, left - 1, nodes)
    }

    fn at(&self, curve: &Segment, t: f64, last: [f64; 2]) -> [f64; 2] {
        let at = self.place(curve.curve.point(t), Some(last));
        if !self.is_tip(at) {
            return at;
        }
        let inwards = if t - curve.start > curve.end - t { curve.start - t } else { curve.end - t };
        self.beside_tip(curve, t, inwards, at, Some(last))
    }

    /// The nodes cut at the seams, and each piece moved into the range of the map.
    fn pieces(&self, curve: &Segment, nodes: &[Node]) -> Vec<Vec<Node>> {
        let mut all = vec![nodes.to_vec()];
        for axis in (0..2).filter(|axis| self.open[*axis]) {
            let (seam, period) = (self.seam[axis], self.period[axis]);
            let turn = |x: f64| ((x - seam) / period).floor();
            let mut result = Vec::new();
            for nodes in all {
                let mut piece = vec![nodes[0]];
                for step in nodes.windows(2) {
                    let (mut from, to) = (step[0], step[1]);
                    // A curve that starts on the seam belongs to the side to which it goes
                    while turn(from.at[axis]) != turn(to.at[axis]) {
                        let up = to.at[axis] > from.at[axis];
                        let level = seam + period * if up { turn(from.at[axis]) + 1.0 } else { turn(from.at[axis]) };
                        if level == to.at[axis] || (from.at[axis] - level).abs() < 1e-12 * period {
                            break;
                        }
                        let (mut a, mut b) = (from.t, to.t);
                        for _ in 0..60 {
                            let middle = (a + b) / 2.0;
                            let at = self.at(curve, middle, between(&[from, to], middle));
                            if (at[axis] < level) == up { a = middle } else { b = middle }
                        }
                        let t = (a + b) / 2.0;
                        let mut at = self.at(curve, t, between(&[from, to], t));
                        at[axis] = level;
                        let node = Node { at, ..self.node(curve, t, at) };
                        piece.push(node);
                        result.push(std::mem::replace(&mut piece, vec![node]));
                        from = node;
                        // From the seam downwards the next step begins on the other side of it
                        if !up {
                            break;
                        }
                    }
                    piece.push(to);
                }
                result.push(piece);
            }
            for piece in &mut result {
                let middle = piece.iter().map(|node| node.at[axis]).sum::<f64>() / piece.len() as f64;
                let shift = turn(middle) * period;
                for node in piece.iter_mut() {
                    node.at[axis] = (node.at[axis] - shift).clamp(seam, seam + period);
                }
            }
            all = result;
        }
        all.retain(|piece| piece[piece.len() - 1].t > piece[0].t);
        all
    }

    /// The curve on the map: a line where it is one, otherwise a spline with the parameter of the curve in space.
    fn flat(&self, nodes: &[Node]) -> Drawn {
        let (first, last) = (nodes[0], nodes[nodes.len() - 1]);
        let (from, to) = (first.t, last.t);
        let off = |t: f64, at: [f64; 2]| {
            let part = (t - from) / (to - from);
            let beside =
                |axis: usize| (first.at[axis] + (last.at[axis] - first.at[axis]) * part - at[axis]) * self.scale[axis];
            beside(0).hypot(beside(1))
        };
        let middle = |step: &[Node]| {
            let t = (step[0].t + step[1].t) / 2.0;
            (t, between(&[step[0], step[1]], t))
        };
        let looks = nodes.iter().map(|node| (node.t, node.at)).chain(nodes.windows(2).map(middle));
        if looks.map(|(t, at)| off(t, at)).fold(0.0, f64::max) < 1e-9 * (1.0 + self.on_map(first.at).length()) {
            return Drawn { flat: self.line(first.at, last.at), from, to };
        }
        let mut points = vec![self.on_map(first.at)];
        let mut knots = vec![from; 4];
        for step in nodes.windows(2) {
            let [a, b] = [step[0], step[1]];
            let [start, end] = slopes(&a, &b);
            let third = (b.t - a.t) / 3.0;
            let beside =
                |at: [f64; 2], slope: [f64; 2], by: f64| self.on_map([at[0] + slope[0] * by, at[1] + slope[1] * by]);
            points.extend([beside(a.at, start, third), beside(b.at, end, -third), self.on_map(b.at)]);
            knots.extend([b.t; 3]);
        }
        knots.push(to);
        let curve = Curve::Spline(Arc::new(Spline { degree: 3, knots, points, weights: Vec::new() }));
        Drawn { flat: Segment { curve, start: from, end: to }, from, to }
    }
}

/// A place of a curve on the map: its parameter, u and v, and how fast these change. At a tip nobody knows how fast.
#[derive(Clone, Copy, Debug)]
struct Node {
    t: f64,
    at: [f64; 2],
    slope: Option<[f64; 2]>,
}

/// How fast u and v change at both ends of a step.
fn slopes(a: &Node, b: &Node) -> [[f64; 2]; 2] {
    let chord = [0, 1].map(|axis| (b.at[axis] - a.at[axis]) / (b.t - a.t));
    [a.slope.unwrap_or(chord), b.slope.unwrap_or(chord)]
}

/// The place of a cubic between two nodes.
fn between(step: &[Node; 2], t: f64) -> [f64; 2] {
    let [a, b] = step;
    let width = b.t - a.t;
    let s = (t - a.t) / width;
    let [start, end] = slopes(a, b);
    let r = 1.0 - s;
    [0, 1].map(|axis| {
        let (p, q) = (a.at[axis] + start[axis] * width / 3.0, b.at[axis] - end[axis] * width / 3.0);
        a.at[axis] * r * r * r + 3.0 * p * r * r * s + 3.0 * q * r * s * s + b.at[axis] * s * s * s
    })
}
