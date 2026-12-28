// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The part of a surface that takes part in a crossing.

use super::cells::Cells;
use super::meet::steps;
use crate::spline::basis::{smooth_parts, span_inside};
use crate::spline::net::{bounds, grown};
use crate::{Curve, Derivatives, Finder, Frame, Segment, Spline, SplineSurface, Surface, angle_near};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Two things that are at most this far apart touch, in millimetres. A place this close to a border counts as inside.
pub const TOUCH: f64 = 1e-6;

/// Below this sine of the angle between two surfaces they count as touching.
pub(super) const LEVEL: f64 = 1e-5;

/// Below this sine of the angle between two surfaces, a border that lies on both is a line on which they touch: their
/// true crossing could run anywhere up to some thousandths of a millimetre beside it.
pub(super) const GRAZE: f64 = 1e-3;

/// A surface with its borders.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    /// The whole surface.
    pub surface: Surface,
    /// Which part of it counts.
    pub borders: Borders,
}

/// Where an area ends.
#[derive(Clone, Debug, PartialEq)]
pub enum Borders {
    /// The surface as far as it goes.
    None,
    /// First and last u, first and last v. An angle that covers a whole turn has no border.
    Window([f64; 4]),
    /// Closed ways on the surface, each segment going on where the one before it ends. The area lies on their left,
    /// seen against the normal u x v.
    Loops(Vec<Vec<Segment>>),
}

impl Area {
    /// The surface as far as it goes. A plane, a cylinder and a cone go on without an end.
    pub fn whole(surface: Surface) -> Area {
        Area { surface, borders: Borders::None }
    }

    /// Says what is wrong with an area whose numbers come from outside.
    pub(super) fn check(&self) -> Result<(), &'static str> {
        self.surface.check()?;
        match &self.borders {
            Borders::Window(window) if window.iter().any(|end| !end.is_finite()) => {
                Err("an end of a window is infinite or not a number")
            }
            _ => Ok(()),
        }
    }

    /// The box around the area, a little larger than needed. `None` when it goes on without an end.
    pub(super) fn reach(&self) -> Option<(Vec3, Vec3)> {
        let window = self.window(None)?;
        let net = net(&self.surface, window);
        Some(bounds(&net.points))
    }

    /// The first and last parameters between which the area lies. A surface without end is cut where it leaves the box
    /// `reach` of its partner.
    fn window(&self, reach: Option<(Vec3, Vec3)>) -> Option<[f64; 4]> {
        if let Borders::Window(window) = self.borders {
            return Some(window);
        }
        let frame = match &self.surface {
            Surface::Spline(spline) => {
                let ((a, b), (c, d)) = (spline.domain_u(), spline.domain_v());
                return Some([a, b, c, d]);
            }
            Surface::Sphere { .. } => return Some([-PI, PI, -FRAC_PI_2, FRAC_PI_2]),
            Surface::Torus { .. } => return Some([-PI, PI, -PI, PI]),
            Surface::Plane { frame } | Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => frame,
        };
        let points: Vec<Vec3> = match (&self.borders, reach) {
            (Borders::Loops(loops), _) => {
                let ends = |segment: &Segment| {
                    let (low, high) = segment.to_spline().bounds();
                    corners(low, high)
                };
                loops.iter().flatten().flat_map(ends).collect()
            }
            (_, Some((low, high))) => corners(low, high).to_vec(),
            _ => return None,
        };
        let local: Vec<Vec3> = points.iter().map(|&p| frame.local(p)).collect();
        let (low, high) = bounds(&local);
        let more = 1.0 + 0.01 * (high - low).length();
        let along = |low: f64, high: f64| (low - more, high + more);
        let (v0, v1) = along(low.z, high.z);
        if let Surface::Plane { .. } = self.surface {
            let ((a, b), (c, d)) = (along(low.x, high.x), along(low.y, high.y));
            return Some([a, b, c, d]);
        }
        if let (Surface::Cone { radius, half_angle, .. }, Borders::Loops(loops)) = (&self.surface, &self.borders) {
            // An area lies on one side of the tip. It holds the tip when its borders go around the axis, all together
            let tip = -radius / half_angle.tan();
            let around = loops.iter().map(|ring| turns(frame, ring)).sum::<f64>().abs() > PI;
            return Some(match low.z + high.z > 2.0 * tip {
                true => [-PI, PI, if around { tip } else { v0.max(tip) }, v1],
                false => [-PI, PI, v0, if around { tip } else { v1.min(tip) }],
            });
        }
        Some([-PI, PI, v0, v1])
    }

    pub(super) fn side(&self, reach: Option<(Vec3, Vec3)>) -> Option<Side<'_>> {
        let window = self.window(reach)?;
        let turn = |low: f64, high: f64| high - low >= TAU * (1.0 - 1e-12);
        let [a, b, c, d] = window;
        let (around, breaks) = match &self.surface {
            Surface::Spline(spline) => {
                let inner = |parts: Vec<f64>, low: f64, high: f64| {
                    let mut result = vec![low];
                    result.extend(parts.into_iter().filter(|&k| k > low && k < high));
                    result.push(high);
                    result
                };
                let (parts_u, parts_v) =
                    (smooth_parts(&spline.knots_u, spline.degree_u), smooth_parts(&spline.knots_v, spline.degree_v));
                let around = [
                    (a, b) == spline.domain_u() && spline.is_closed_u(),
                    (c, d) == spline.domain_v() && spline.is_closed_v(),
                ];
                (around, [inner(parts_u, a, b), inner(parts_v, c, d)])
            }
            surface => {
                let around = [
                    !matches!(surface, Surface::Plane { .. }) && turn(a, b),
                    matches!(surface, Surface::Torus { .. }) && turn(c, d),
                ];
                (around, [vec![a, b], vec![c, d]])
            }
        };
        let endless = match &self.surface {
            Surface::Plane { .. } | Surface::Spline(_) => [false; 2],
            Surface::Sphere { .. } => [around[0], d - c >= PI * (1.0 - 1e-12)],
            _ => around,
        };
        let finder = match &self.surface {
            Surface::Spline(spline) => Some(spline.finder()),
            _ => None,
        };
        let mut speeds = (0.0f64, 0.0f64);
        for i in 0..25 {
            let (s, t) = ((i / 5) as f64 / 4.0, (i % 5) as f64 / 4.0);
            let d = self.surface.derivatives(a + (b - a) * s, c + (d - c) * t);
            speeds = (speeds.0.max(d.u.length()), speeds.1.max(d.v.length()));
        }
        let (edges, rings) = (Vec::new(), Vec::new());
        let mut side = Side { surface: &self.surface, window, around, endless, breaks, edges, rings, finder, speeds };
        match &self.borders {
            Borders::None => {
                if let Surface::Spline(_) = self.surface {
                    side.edges = side.window_edges();
                }
            }
            Borders::Window(_) => side.edges = side.window_edges(),
            Borders::Loops(loops) => {
                side.edges = loops.iter().flatten().cloned().collect();
                side.rings = loops.iter().map(|ring| side.flat(ring)).collect();
            }
        }
        Some(side)
    }
}

/// The angle by which a closed way goes around the z axis of a frame.
fn turns(frame: &Frame, ring: &[Segment]) -> f64 {
    let mut sum = 0.0;
    for segment in ring {
        let spline = segment.to_spline();
        let places: Vec<Vec3> = spline.facets(1e-3).into_iter().map(|t| frame.local(spline.point(t))).collect();
        for pair in places.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            sum += (a.x * b.y - a.y * b.x).atan2(a.x * b.x + a.y * b.y);
        }
    }
    sum
}

fn corners(low: Vec3, high: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        let pick = |bit: usize, low: f64, high: f64| if i >> bit & 1 == 0 { low } else { high };
        Vec3::new(pick(0, low.x, high.x), pick(1, low.y, high.y), pick(2, low.z, high.z))
    })
}

/// A window of a surface as an exact spline. Heights and lengths keep their parameters, angles keep them at the
/// quarters and nearly between them.
pub(crate) fn net(surface: &Surface, [a, b, c, d]: [f64; 4]) -> SplineSurface {
    let ruled = |frame: &Frame| {
        let line = Spline {
            degree: 1,
            knots: vec![c, c, d, d],
            points: vec![surface.point(0.0, c), surface.point(0.0, d)],
            weights: Vec::new(),
        };
        SplineSurface::revolved(&line, frame, a, b)
    };
    match surface {
        Surface::Plane { .. } => SplineSurface {
            degree_u: 1,
            degree_v: 1,
            knots_u: vec![a, a, b, b],
            knots_v: vec![c, c, d, d],
            points: vec![surface.point(a, c), surface.point(a, d), surface.point(b, c), surface.point(b, d)],
            weights: Vec::new(),
        },
        Surface::Cylinder { frame, .. } => ruled(frame),
        Surface::Cone { frame, radius, half_angle } => {
            let tip = -radius / half_angle.tan();
            let net = ruled(frame);
            if tip > c && tip < d { net.with_knot_v(tip, 1) } else { net }
        }
        Surface::Sphere { frame, radius } => outline(frame, 0.0, *radius, [a, b, c, d]),
        Surface::Torus { frame, major, minor } => outline(frame, *major, *minor, [a, b, c, d]),
        Surface::Spline(spline) => {
            if ((a, b), (c, d)) == (spline.domain_u(), spline.domain_v()) {
                (**spline).clone()
            } else {
                spline.piece((a, b), (c, d))
            }
        }
    }
}

fn outline(frame: &Frame, major: f64, minor: f64, [a, b, c, d]: [f64; 4]) -> SplineSurface {
    // From x towards z
    let around = Frame { origin: frame.origin + frame.x * major, x: frame.x, y: frame.z, z: -frame.y };
    let circle = Segment { curve: Curve::Circle { frame: around, radius: minor }, start: c, end: d };
    SplineSurface::revolved(&circle.to_spline(), frame, a, b)
}

/// An area, prepared for a crossing.
pub struct Side<'a> {
    pub surface: &'a Surface,
    pub window: [f64; 4],
    /// u or v goes around: its first and its last value are the same place and no border.
    pub around: [bool; 2],
    /// u or v can run on without an end, in formulas as well.
    pub endless: [bool; 2],
    /// The places along u and v between which the surface has no kink, the ends of the window included.
    pub breaks: [Vec<f64>; 2],
    pub edges: Vec<Segment>,
    /// The loops in the plane of u and v, without the seams of a closed surface.
    rings: Vec<Vec<Vec<(f64, f64)>>>,
    finder: Option<Finder<'a>>,
    /// The largest speeds of the point along u and v, at a few places.
    speeds: (f64, f64),
}

impl Side<'_> {
    pub fn cells(&self) -> (SplineSurface, Cells) {
        let net = net(self.surface, self.window);
        let cells = Cells::of_surface(&net);
        (net, cells)
    }

    /// The parameters of the surface for those of its net.
    pub fn of_net(&self, net: &SplineSurface, u: f64, v: f64) -> (f64, f64) {
        match self.surface {
            Surface::Spline(_) | Surface::Plane { .. } => (u, v),
            surface => {
                let foot = surface.nearest(net.point(u, v));
                self.near((foot.u, foot.v), (u, v))
            }
        }
    }

    /// The same place with its angles as close as possible to those of another one.
    pub fn near(&self, (u, v): (f64, f64), other: (f64, f64)) -> (f64, f64) {
        match self.surface {
            Surface::Spline(_) | Surface::Plane { .. } => (u, v),
            Surface::Torus { .. } => (angle_near(u, other.0), angle_near(v, other.1)),
            _ => (angle_near(u, other.0), v),
        }
    }

    /// The same place inside the window, when it has one there.
    pub fn to_window(&self, place: (f64, f64)) -> (f64, f64) {
        let [a, b, c, d] = self.window;
        if let Surface::Spline(_) = self.surface {
            let back = |around: bool, t: f64, low: f64, high: f64| {
                if around && (t < low || t > high) { low + (t - low).rem_euclid(high - low) } else { t }
            };
            return (back(self.around[0], place.0, a, b), back(self.around[1], place.1, c, d));
        }
        self.near(place, ((a + b) * 0.5, (c + d) * 0.5))
    }

    /// The parameters of the point of the surface that is nearest to p.
    pub fn find(&self, p: Vec3) -> (f64, f64) {
        let foot = match &self.finder {
            Some(finder) => finder.nearest(p),
            None => self.surface.nearest(p),
        };
        self.to_window((foot.u, foot.v))
    }

    /// The smooth part of the window that holds a place.
    pub fn part(&self, (u, v): (f64, f64)) -> [f64; 4] {
        let one = |k: usize, t: f64| {
            if self.endless[k] {
                return (f64::NEG_INFINITY, f64::INFINITY);
            }
            let breaks = &self.breaks[k];
            let after = breaks.partition_point(|&k| k <= t).clamp(1, breaks.len() - 1);
            (breaks[after - 1], breaks[after])
        };
        let ((a, b), (c, d)) = (one(0, u), one(1, v));
        [a, b, c, d]
    }

    /// For a place more than 1e-9 mm outside of a part: the same place seen from the part next to it, where there is one.
    pub fn next_part(&self, place: (f64, f64), part: &[f64; 4]) -> Option<((f64, f64), [f64; 4])> {
        let d = self.at(place, part);
        let one = |k: usize, t: f64, low: f64, high: f64, way: Vec3| {
            let off = (low - t).max(t - high) * way.length();
            if self.endless[k] || off.is_nan() || off <= 1e-9 {
                return None;
            }
            let breaks = &self.breaks[k];
            let last = breaks.len() - 1;
            if t > high {
                let i = breaks.iter().position(|&b| b == high)?;
                if i < last {
                    Some((t, high, breaks[i + 1]))
                } else {
                    self.around[k].then(|| (breaks[0], breaks[0], breaks[1]))
                }
            } else {
                let i = breaks.iter().position(|&b| b == low)?;
                if i > 0 {
                    Some((t, breaks[i - 1], low))
                } else {
                    self.around[k].then(|| (breaks[last], breaks[last - 1], breaks[last]))
                }
            }
        };
        let u = one(0, place.0, part[0], part[1], d.u);
        let v = one(1, place.1, part[2], part[3], d.v);
        if u.is_none() && v.is_none() {
            return None;
        }
        let (u, a, b) = u.unwrap_or((place.0, part[0], part[1]));
        let (v, c, e) = v.unwrap_or((place.1, part[2], part[3]));
        Some(((u, v), [a, b, c, e]))
    }

    /// Point and derivatives as that part says, also a little outside of it.
    pub fn at(&self, (u, v): (f64, f64), part: &[f64; 4]) -> Derivatives {
        match self.surface {
            Surface::Spline(spline) => {
                let span_u = span_inside(&spline.knots_u, spline.degree_u, u.max(part[0]), part[1]);
                let span_v = span_inside(&spline.knots_v, spline.degree_v, v.max(part[2]), part[3]);
                spline.derivatives_in(span_u, span_v, u, v)
            }
            surface => surface.derivatives(u, v),
        }
    }

    /// The nearest place, searched from another one close by.
    pub fn foot(&self, p: Vec3, from: (f64, f64)) -> (f64, f64) {
        match self.surface {
            Surface::Spline(spline) => {
                let mut foot = spline.nearest_from(p, from.0, from.1);
                let [a, b, c, d] = self.window;
                // The way can go on behind the seam of a closed surface
                let behind = |t: f64, low: f64, high: f64| if t == low { high } else { low };
                if self.around[0] && (foot.u == a || foot.u == b) {
                    let other = spline.nearest_from(p, behind(foot.u, a, b), foot.v);
                    foot = if other.distance.abs() < foot.distance.abs() { other } else { foot };
                }
                if self.around[1] && (foot.v == c || foot.v == d) {
                    let other = spline.nearest_from(p, foot.u, behind(foot.v, c, d));
                    foot = if other.distance.abs() < foot.distance.abs() { other } else { foot };
                }
                (foot.u, foot.v)
            }
            surface => {
                let foot = surface.nearest(p);
                self.near((foot.u, foot.v), from)
            }
        }
    }

    /// The place to which one comes from `place`, where the surface has the derivatives `d`, by going along `way`.
    pub fn step(
        &self,
        place: (f64, f64),
        d: &Derivatives,
        part: &[f64; 4],
        way: Vec3,
        across_poles: bool,
    ) -> Option<(f64, f64)> {
        let (u, v) = steps(d, way)?;
        let Surface::Spline(_) = self.surface else {
            return Some(self.foot(d.point + way, place));
        };
        let next = (place.0 + u, place.1 + v);
        if !across_poles || u.abs() <= 0.1 * (part[1] - part[0]) && v.abs() <= 0.1 * (part[3] - part[2]) {
            return Some(next);
        }
        // Beside a pole a short way can be half a turn
        if d.u.length() > 0.02 * self.speeds.0 && d.v.length() > 0.02 * self.speeds.1 {
            return Some(next);
        }
        let there = self.find(d.point + way);
        let inside = there.0 >= part[0] && there.0 <= part[1] && there.1 >= part[2] && there.1 <= part[3];
        Some(if inside { there } else { next })
    }

    /// Is a place in a part, or at most `TOUCH` outside of it?
    pub fn in_part(&self, place: (f64, f64), part: &[f64; 4]) -> bool {
        let d = self.at(place, part);
        let off = |t: f64, low: f64, high: f64, way: Vec3| (low - t).max(t - high) * way.length() > TOUCH;
        !(!self.endless[0] && off(place.0, part[0], part[1], d.u)
            || !self.endless[1] && off(place.1, part[2], part[3], d.v))
    }

    /// Is a place in the window, or at most `margin` millimetres outside of it?
    pub fn in_window(&self, place: (f64, f64), d: &Derivatives, margin: f64) -> bool {
        let [a, b, c, e] = self.window;
        let fits = |around: bool, t: f64, low: f64, high: f64, way: Vec3| {
            let off = (low - t).max(t - high);
            around || off <= 0.0 || off * way.length() <= margin
        };
        fits(self.around[0] || self.endless[0], place.0, a, b, d.u)
            && fits(self.around[1] || self.endless[1], place.1, c, e, d.v)
    }

    /// Does the area hold a place of the surface? Its border belongs to it.
    pub fn holds(&self, place: (f64, f64), point: Vec3) -> bool {
        let place = self.to_window(place);
        let d = self.surface.derivatives(place.0, place.1);
        if !self.in_window(place, &d, TOUCH) {
            return false;
        }
        if self.rings.is_empty() {
            return true;
        }
        if self.edges.iter().any(|edge| (edge.curve.point(edge.nearest(point)) - point).length() <= TOUCH) {
            return true;
        }
        self.left_of_rings(place)
    }

    /// Walks from the place straight to a point of a border, in the plane of u and v, and looks from which side the
    /// first border on the way is met.
    fn left_of_rings(&self, (u, v): (f64, f64)) -> bool {
        let turn_u = if self.around[0] { self.window[1] - self.window[0] } else { 0.0 };
        let turn_v = if self.around[1] { self.window[3] - self.window[2] } else { 0.0 };
        let mut best = (0.0, true);
        for ring in &self.rings {
            for line in ring {
                let Some(goal) = line.windows(2).nth((line.len() - 1) / 2) else {
                    continue;
                };
                // A little off the middle, so that the way seldom meets a corner of another line
                let goal = (goal[0].0 * 0.4142 + goal[1].0 * 0.5858, goal[0].1 * 0.4142 + goal[1].1 * 0.5858);
                let closer = |t: f64, other: f64, turn: f64| {
                    if turn > 0.0 { t - ((t - other) / turn).round() * turn } else { t }
                };
                let goal = (closer(goal.0, u, turn_u), closer(goal.1, v, turn_v));
                let (sure, left) = self.first_border((u, v), goal, turn_u, turn_v);
                if sure > best.0 {
                    best = (sure, left);
                }
                if best.0 > 0.05 {
                    return best.1;
                }
            }
        }
        best.1
    }

    /// How clearly the first border is met (0 along it or at its corner, 1 in the middle at a right angle), and whether
    /// one comes from its left.
    fn first_border(&self, from: (f64, f64), goal: (f64, f64), turn_u: f64, turn_v: f64) -> (f64, bool) {
        let way = (goal.0 - from.0, goal.1 - from.1);
        let mut first = (f64::INFINITY, 0.0, true);
        let shifts = |turn: f64, low: f64, high: f64, least: f64, most: f64| {
            if turn == 0.0 {
                return (0, 0);
            }
            (((low - most) / turn).ceil() as i64, ((high - least) / turn).floor() as i64)
        };
        for line in self.rings.iter().flatten() {
            for pair in line.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let across_u = shifts(turn_u, from.0.min(goal.0), from.0.max(goal.0), a.0.min(b.0), a.0.max(b.0));
                let across_v = shifts(turn_v, from.1.min(goal.1), from.1.max(goal.1), a.1.min(b.1), a.1.max(b.1));
                for k in across_u.0..=across_u.1 {
                    for l in across_v.0..=across_v.1 {
                        let a = (a.0 + k as f64 * turn_u - from.0, a.1 + l as f64 * turn_v - from.1);
                        let edge = (b.0 - pair[0].0, b.1 - pair[0].1);
                        let det = way.0 * edge.1 - way.1 * edge.0;
                        if det == 0.0 {
                            continue;
                        }
                        let along = (a.0 * edge.1 - a.1 * edge.0) / det;
                        let place = (a.0 * way.1 - a.1 * way.0) / det;
                        if (0.0..=1.0 + 1e-9).contains(&along)
                            && (-1e-9..=1.0 + 1e-9).contains(&place)
                            && along < first.0
                        {
                            let size = way.0.hypot(way.1) * edge.0.hypot(edge.1);
                            let sure = (det.abs() / size).min(4.0 * place.min(1.0 - place).max(0.0));
                            // One that comes from the left of the border sees it run from right to left
                            first = (along, sure, det > 0.0);
                        }
                    }
                }
            }
        }
        (first.1, first.2)
    }

    /// The window's border as curves on the surface, where it has one.
    fn window_edges(&self) -> Vec<Segment> {
        let [a, b, c, d] = self.window;
        let mut result = Vec::new();
        for (index, u) in [(0, a), (1, b)] {
            if !self.around[0] {
                result.extend(self.line(true, u, (c, d)).map(|line| if index == 0 { line.reversed() } else { line }));
            }
        }
        for (index, v) in [(0, c), (1, d)] {
            if !self.around[1] {
                result.extend(self.line(false, v, (a, b)).map(|line| if index == 0 { line } else { line.reversed() }));
            }
        }
        result
    }

    /// The curve with a fixed u (or v) between two parameters. `None` where it is only a point.
    fn line(&self, fixed_u: bool, t: f64, (from, to): (f64, f64)) -> Option<Segment> {
        let surface = self.surface;
        let (frame, out, height) = match surface {
            Surface::Spline(spline) => {
                let line = if fixed_u { spline.line_at_u(t) } else { spline.line_at_v(t) };
                let (low, high) = bounds(&line.points);
                if (high - low).length() < TOUCH {
                    return None;
                }
                return Some(Segment { curve: Curve::Spline(line.into()), start: from, end: to });
            }
            Surface::Plane { frame } => {
                let (origin, direction) =
                    if fixed_u { (surface.point(t, 0.0), frame.y) } else { (surface.point(0.0, t), frame.x) };
                return Some(Segment { curve: Curve::Line { origin, direction }, start: from, end: to });
            }
            Surface::Cylinder { frame, radius } => (frame, *radius, t),
            Surface::Cone { frame, radius, half_angle } => (frame, radius + t * half_angle.tan(), t),
            Surface::Sphere { frame, radius } => (frame, radius * t.cos(), radius * t.sin()),
            Surface::Torus { frame, major, minor } => (frame, major + minor * t.cos(), minor * t.sin()),
        };
        if !fixed_u {
            let origin = frame.origin + frame.z * height;
            // Behind the tip of a cone the circle lies across the axis
            let sign = if out < 0.0 { -1.0 } else { 1.0 };
            let around = Frame { origin, x: frame.x * sign, y: frame.y * sign, z: frame.z };
            if out.abs() < TOUCH {
                return None;
            }
            return Some(Segment { curve: Curve::Circle { frame: around, radius: out.abs() }, start: from, end: to });
        }
        let (sin, cos) = t.sin_cos();
        let outwards = frame.x * cos + frame.y * sin;
        let circle = |major: f64, minor: f64| {
            let around =
                Frame { origin: frame.origin + outwards * major, x: outwards, y: frame.z, z: outwards.cross(frame.z) };
            Segment { curve: Curve::Circle { frame: around, radius: minor }, start: from, end: to }
        };
        Some(match surface {
            Surface::Sphere { radius, .. } => circle(0.0, *radius),
            Surface::Torus { major, minor, .. } => circle(*major, *minor),
            surface => {
                let (start, end) = (surface.point(t, from), surface.point(t, to));
                let direction = (end - start).unit()?;
                Segment { curve: Curve::Line { origin: start, direction }, start: 0.0, end: (end - start).length() }
            }
        })
    }

    /// The next place of a line in the plane of u and v. Where the line went over the seam of a closed spline surface, it
    /// goes on beyond the end of the domain, instead of back across all of it.
    fn beyond_seam(&self, (u, v): (f64, f64), before: (f64, f64)) -> (f64, f64) {
        let Surface::Spline(_) = self.surface else { return (u, v) };
        let [a, b, c, d] = self.window;
        let one = |around: bool, t: f64, before: f64, turn: f64| {
            if around { t - ((t - before) / turn).round() * turn } else { t }
        };
        (one(self.around[0], u, before.0, b - a), one(self.around[1], v, before.1, d - c))
    }

    /// A loop as lines in the plane of u and v, one for each segment.
    fn flat(&self, ring: &[Segment]) -> Vec<Vec<(f64, f64)>> {
        let mut result = Vec::new();
        for segment in ring {
            let spline = segment.to_spline();
            let places = spline.facets(1e-3);
            let mut line: Vec<(f64, f64)> = Vec::with_capacity(places.len());
            // From the middle outwards, because an end can lie on a seam
            let middle = places.len() / 2;
            let first = match self.surface {
                Surface::Spline(_) => self.find(spline.point((places[middle] + places[middle.max(1) - 1]) * 0.5)),
                _ => self.to_window(self.foot(spline.point(places[middle]), (0.0, 0.0))),
            };
            let mut last = first;
            for &t in places[..middle].iter().rev() {
                last = self.foot(spline.point(t), last);
                line.push(self.beyond_seam(last, *line.last().unwrap_or(&first)));
            }
            line.reverse();
            last = first;
            for &t in &places[middle..] {
                last = self.foot(spline.point(t), last);
                line.push(self.beyond_seam(last, *line.last().unwrap_or(&first)));
            }
            let on_seam = |around: bool, ends: [f64; 2], get: &dyn Fn(&(f64, f64)) -> f64| {
                around
                    && matches!(self.surface, Surface::Spline(_))
                    && ends.iter().any(|end| line.iter().all(|p| (get(p) - end).abs() < 1e-7 * (ends[1] - ends[0])))
            };
            let [a, b, c, d] = self.window;
            if !on_seam(self.around[0], [a, b], &|p| p.0) && !on_seam(self.around[1], [c, d], &|p| p.1) {
                result.push(line);
            }
        }
        result
    }
}

/// The box around both.
pub(super) fn joined(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> (Vec3, Vec3) {
    let (low, high) = grown(a.0, a.1, b.0);
    grown(low, high, b.1)
}
