// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The borders of a face in the parameters u and v of its surface.

use crate::exact::{Body, Side};
use crate::measure::Ground;
use geom::{Curve, Segment, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Lengths up to this count as none, in millimetres.
pub(super) const SAME: f64 = 1e-6;
/// How far an edge may run beside its chords on the chart, in millimetres. Only the order of places depends on it.
const COARSE: f64 = 0.02;
/// An edge has at least so many steps.
const STEPS: usize = 8;

/// A value of u (`axis` 0) or v (`axis` 1) for which the surface is only a point.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tip {
    pub axis: usize,
    pub at: f64,
    pub point: Vec3,
}

/// A surface with what has to be known about its parameters.
pub(super) struct Chart<'a> {
    pub ground: Ground<'a>,
    /// After how much u and v the surface comes back to itself; 0 where it does not.
    pub period: [f64; 2],
    pub tips: Vec<Tip>,
}

/// An edge as a loop walks it, with places on the way.
#[derive(Clone, Debug)]
pub(super) struct Walk {
    pub side: Side,
    /// The parameter of the curve, and u and v, from the first place to the last. They go on over the beginning of the
    /// surface, and each walk goes on where the one before has ended, but for a jump at a tip.
    pub places: Vec<(f64, [f64; 2])>,
    /// The curve of the edge.
    pub curve: Curve,
    /// The tips where it begins and ends.
    pub tips: [Option<usize>; 2],
}

impl Walk {
    /// u and v where it ends.
    pub fn end(&self) -> [f64; 2] {
        self.places[self.places.len() - 1].1
    }
}

impl<'a> Chart<'a> {
    pub fn new(surface: &'a Surface) -> Chart<'a> {
        let mut tips = Vec::new();
        let mut period = [0.0; 2];
        match surface {
            Surface::Plane { .. } => {}
            Surface::Cylinder { .. } => period[0] = TAU,
            Surface::Cone { frame, radius, half_angle } => {
                period[0] = TAU;
                let at = -radius / half_angle.tan();
                tips.push(Tip { axis: 1, at, point: frame.origin + frame.z * at });
            }
            Surface::Sphere { frame, radius } => {
                period[0] = TAU;
                for side in [-1.0, 1.0] {
                    tips.push(Tip { axis: 1, at: side * FRAC_PI_2, point: frame.origin + frame.z * (side * radius) });
                }
            }
            Surface::Torus { frame, major, minor } => {
                period = [TAU; 2];
                if major <= minor {
                    let v = (-major / minor).acos();
                    for at in [v, -v] {
                        tips.push(Tip { axis: 1, at, point: frame.origin + frame.z * (minor * at.sin()) });
                    }
                }
            }
            Surface::Spline(spline) => {
                let (u, v) = (spline.domain_u(), spline.domain_v());
                period = [
                    if spline.is_closed_u() { u.1 - u.0 } else { 0.0 },
                    if spline.is_closed_v() { v.1 - v.0 } else { 0.0 },
                ];
                for (axis, (first, last)) in [u, v].into_iter().enumerate() {
                    for at in [first, last] {
                        let line = if axis == 0 { spline.line_at_u(at) } else { spline.line_at_v(at) };
                        let point = line.points[0];
                        if line.points.iter().all(|p| (*p - point).length() < SAME) {
                            tips.push(Tip { axis, at, point });
                        }
                    }
                }
            }
        }
        Chart { ground: Ground::new(surface), period, tips }
    }

    pub fn surface(&self) -> &'a Surface {
        self.ground.surface
    }

    /// The first and the last u or v. Endless where the surface is, or where it comes back to itself.
    pub fn ends(&self, axis: usize) -> [f64; 2] {
        let endless = [f64::NEG_INFINITY, f64::INFINITY];
        match self.surface() {
            Surface::Spline(spline) if self.period[axis] == 0.0 => {
                let (first, last) = if axis == 0 { spline.domain_u() } else { spline.domain_v() };
                [first, last]
            }
            Surface::Sphere { .. } if axis == 1 => [-FRAC_PI_2, FRAC_PI_2],
            _ => endless,
        }
    }

    /// The copy of a value that is nearest to another one.
    pub fn beside(&self, axis: usize, value: f64, near: f64) -> f64 {
        let period = self.period[axis];
        if period > 0.0 { value - ((value - near) / period).round() * period } else { value }
    }

    /// u and v of a point of the surface, of its copies the one nearest to `before`.
    pub fn place(&self, p: Vec3, before: Option<[f64; 2]>) -> [f64; 2] {
        let foot = self.ground.place(p);
        let Some(before) = before else { return [foot.u, foot.v] };
        [self.beside(0, foot.u, before[0]), self.beside(1, foot.v, before[1])]
    }

    /// The point with these parameters.
    pub fn point(&self, at: [f64; 2]) -> Vec3 {
        let [u, v] = self.inside(at);
        self.surface().point(u, v)
    }

    /// The same place within the ends of the surface.
    pub fn inside(&self, mut at: [f64; 2]) -> [f64; 2] {
        if let Surface::Spline(spline) = self.surface() {
            for (axis, (first, last)) in [spline.domain_u(), spline.domain_v()].into_iter().enumerate() {
                if self.period[axis] > 0.0 && !(first..=last).contains(&at[axis]) {
                    at[axis] = first + (at[axis] - first).rem_euclid(last - first);
                }
                at[axis] = at[axis].clamp(first, last);
            }
        }
        at
    }

    /// How many millimetres a step of 1 along u and v is at a place.
    pub fn scale(&self, at: [f64; 2]) -> [f64; 2] {
        let [u, v] = self.inside(at);
        let there = self.surface().derivatives(u, v);
        [there.u.length(), there.v.length()]
    }

    /// The parameter around a tip, and how far it jumps there from the end of one walk to the start of the next: the face lies
    /// on the left. `None` where the walks do not meet in a tip.
    pub fn jump(&self, last: &Walk, next: &Walk) -> Option<(usize, f64)> {
        let (from, to) = (last.end(), next.places[0].1);
        let &Tip { axis, at, .. } = &self.tips[last.tips[1].filter(|_| next.tips[0] == last.tips[1])?];
        // From where the walk came to the tip one sees whether it is a lower or an upper end
        let rises = (last.places[last.places.len() - 2].1[axis] < at) == (axis == 1);
        let period = self.period[1 - axis];
        if period == 0.0 {
            return Some((1 - axis, to[1 - axis] - from[1 - axis]));
        }
        let way = (to[1 - axis] - from[1 - axis]).rem_euclid(period);
        let is_whole = way.min(period - way) < 1e-9 * period;
        let way = match (is_whole, rises) {
            (true, true) => -period,
            (true, false) => period,
            (false, true) => way - period,
            (false, false) => way,
        };
        Some((1 - axis, way))
    }

    /// The tip that a point is, within `near` millimetres.
    pub fn tip(&self, p: Vec3, near: f64) -> Option<usize> {
        self.tips.iter().position(|tip| (tip.point - p).length() <= near)
    }

    /// The places of a walk along an edge. `before` is where the last walk ended.
    pub fn walk(&self, body: &Body, side: Side, before: Option<[f64; 2]>, near: f64) -> Result<Walk> {
        let edge = &body.edges[side.edge as usize];
        let stops = stops(&edge.curve, side.forward)?;
        let points: Vec<Vec3> = stops.iter().map(|&t| edge.curve.curve.point(t)).collect();
        let count = points.len();
        let mut places: Vec<[f64; 2]> = Vec::with_capacity(count);
        // A tip has no place of its own along the parameter that goes around it: the walk comes to it straight on
        let tips: Vec<Option<usize>> = points.iter().map(|p| self.tip(*p, near)).collect();
        if tips[1..count - 1].iter().any(Option::is_some) {
            return Err(Error::broken("a walk goes through a tip that was not made a corner"));
        }
        // The first place away from a tip leads
        let lead = usize::from(tips[0].is_some());
        let mut last = before;
        for k in lead..count {
            if let Some(tip) = tips[k] {
                let tip = &self.tips[tip];
                let mut at = places[places.len() - 1];
                if places.len() > 1 {
                    let (there, back) = (at, places[places.len() - 2]);
                    at[1 - tip.axis] = there[1 - tip.axis] + self.onwards(tip, back, there);
                }
                at[tip.axis] = tip.at;
                places.push(at);
                continue;
            }
            let at = self.place(points[k], last);
            last = Some(at);
            places.push(at);
        }
        if let Some(tip) = tips[0] {
            let tip = &self.tips[tip];
            let mut at = places[0];
            if places.len() > 2 {
                at[1 - tip.axis] += self.onwards(tip, places[1], places[0]);
            }
            at[tip.axis] = tip.at;
            places.insert(0, at);
        }
        let places = stops.into_iter().zip(places).collect();
        Ok(Walk { side, places, curve: edge.curve.curve.clone(), tips: [tips[0], tips[count - 1]] })
    }

    /// How far the parameter around a tip still turns on the last step to it.
    fn onwards(&self, tip: &Tip, back: [f64; 2], there: [f64; 2]) -> f64 {
        let way = there[tip.axis] - back[tip.axis];
        let left = tip.at - there[tip.axis];
        if way == 0.0 { 0.0 } else { (there[1 - tip.axis] - back[1 - tip.axis]) * left / way }
    }
}

/// Places on a curve that are near enough for its way to be known, from its start to its end or back.
pub(super) fn stops(curve: &Segment, forward: bool) -> Result<Vec<f64>> {
    let mut stops = match &curve.curve {
        Curve::Line { .. } => vec![curve.start, curve.end],
        // The list of `facets` begins elsewhere when a circle is closed
        Curve::Circle { radius, .. } => even(curve, *radius),
        Curve::Ellipse { major, minor, .. } => even(curve, major.max(*minor)),
        Curve::Spline(_) => curve.facets(COARSE, &[])?,
    };
    while stops.len() <= STEPS {
        let halves = stops.windows(2).flat_map(|pair| [pair[0], (pair[0] + pair[1]) * 0.5]);
        stops = halves.chain([stops[stops.len() - 1]]).collect();
    }
    if !forward {
        stops.reverse();
    }
    Ok(stops)
}

fn even(curve: &Segment, radius: f64) -> Vec<f64> {
    let turn = curve.end - curve.start;
    let step = (8.0 * COARSE / radius).sqrt().clamp(1e-3, 0.5);
    let count = (turn.abs() / step).ceil().max(1.0) as usize;
    (0..=count).map(|k| if k == count { curve.end } else { curve.start + turn * k as f64 / count as f64 }).collect()
}

/// A loop of walks, each from where the last one ended. At a tip the parameter around it jumps: the face lies on the left of
/// the way, so the jump goes back along the upper end and on along the lower one.
pub(super) fn round(chart: &Chart, body: &Body, sides: &[Side], near: f64) -> Result<Vec<Walk>> {
    let mut walks: Vec<Walk> = Vec::with_capacity(sides.len());
    for &side in sides {
        let before = walks.last().map(Walk::end);
        let mut walk = chart.walk(body, side, before, near)?;
        if let Some((axis, way)) = walks.last().and_then(|last| chart.jump(last, &walk)) {
            let shift = walks[walks.len() - 1].end()[axis] + way - walk.places[0].1[axis];
            walk.places.iter_mut().for_each(|place| place.1[axis] += shift);
        }
        walks.push(walk);
    }
    Ok(walks)
}

/// How often a loop runs around the surface along u and along v.
pub(super) fn turns(chart: &Chart, walks: &[Walk]) -> [i32; 2] {
    let mut sum = [0.0; 2];
    for (k, walk) in walks.iter().enumerate() {
        let (first, last) = (walk.places[0].1, walk.end());
        for axis in 0..2 {
            sum[axis] += last[axis] - first[axis];
        }
        if let Some((axis, way)) = chart.jump(walk, &walks[(k + 1) % walks.len()]) {
            sum[axis] += way;
        }
    }
    [0, 1].map(|axis| {
        let period = chart.period[axis];
        if period > 0.0 { (sum[axis] / period).round() as i32 } else { 0 }
    })
}
