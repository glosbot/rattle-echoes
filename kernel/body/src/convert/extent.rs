// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far a face reaches over the parameters of its surface, and its area.

use super::chart::{Chart, Walk, round, turns};
use super::grid::NEAR;
use super::plan::{oriented, quiet};
use crate::exact::{Body, Face, Side};
use geom::{SplineSurface, Surface};
use num::{Error, Result};
use std::cell::Cell;

/// The places and shares of the rule of Gauss with 8 places between 0 and 1. It is exact up to degree 15.
const GAUSS: [(f64, f64); 8] = [
    (0.019855071751231912, 0.05061426814518813),
    (0.10166676129318664, 0.11119051722668724),
    (0.2372337950418355, 0.15685332293894363),
    (0.4082826787521751, 0.18134189168918100),
    (0.5917173212478249, 0.18134189168918100),
    (0.7627662049581645, 0.15685332293894363),
    (0.8983332387068134, 0.11119051722668724),
    (0.9801449282487681, 0.05061426814518813),
];

/// A face laid out on the parameters of its surface.
pub(super) struct Laid<'a> {
    pub chart: Chart<'a>,
    /// Its loops, seen so that the face lies on their left.
    pub loops: Vec<Vec<Walk>>,
    /// The lowest and the highest u and v that it reaches.
    pub range: [[f64; 2]; 2],
    /// Whether it goes all around along u and along v.
    pub full: [bool; 2],
    /// Places on its borders at which a neighbour is cut already.
    pub marks: Vec<[f64; 2]>,
    /// How far the cuts of this face are moved, in millimetres, because they made an edge that is too short.
    pub nudge: f64,
    /// Whether a cut was moved into a corner of the face.
    pub is_led: Cell<bool>,
    /// It is the whole surface but for holes.
    is_whole: bool,
}

impl<'a> Laid<'a> {
    /// `sides` are the loops of the face without its seams. The edges must have corners at the tips of the surface.
    pub fn new(body: &Body, face: &'a Face, sides: &[Vec<Side>]) -> Result<Laid<'a>> {
        let chart = Chart::new(&face.surface);
        let near = NEAR.max(2.0 * body.gap);
        let (sides, _) = oriented(&chart, body, face, sides);
        let loops: Vec<Vec<Walk>> =
            sides.iter().map(|sides| round(&chart, body, sides, near)).collect::<Result<_>>()?;
        let turns: Vec<[i32; 2]> = loops.iter().map(|walks| turns(&chart, walks)).collect();
        let mut full = [false; 2];
        let mut range = [[0.0; 2]; 2];
        let outer = (0..loops.len()).find(|&k| turns[k] == [0; 2] && area_of(&loops[k]) > 0.0);
        if let Some(outer) = outer.filter(|_| turns.iter().all(|own| *own == [0; 2])) {
            range = [0, 1].map(|axis| values(&chart, &loops[outer], axis));
            return Ok(Laid {
                chart,
                loops,
                range,
                full,
                marks: Vec::new(),
                nudge: 0.0,
                is_led: Cell::new(false),
                is_whole: false,
            });
        }
        for axis in 0..2 {
            let period = chart.period[axis];
            let other = 1 - axis;
            if period > 0.0 && (turns.iter().all(|own| own[other] == 0)) {
                let start = match &face.surface {
                    // Its own seam is a line in any case
                    Surface::Spline(spline) => [spline.domain_u().0, spline.domain_v().0][axis],
                    _ if loops.is_empty() => 0.0,
                    _ => quiet(&chart, body, &loops, axis),
                };
                (range[axis], full[axis]) = ([start, start + period], true);
                continue;
            }
            // The loops around the other way bound it: on their left lies the face
            let mut ends = Self::reach(&chart, axis);
            let mut found = [None::<f64>; 2];
            for (walks, turns) in loops.iter().zip(&turns).filter(|(_, turns)| turns[other] != 0) {
                let is_low = (turns[other] > 0) == (axis == 1);
                let [low, high] = values(&chart, walks, axis);
                let (own, value) = if is_low { (&mut found[0], low) } else { (&mut found[1], high) };
                *own = Some(own.map_or(value, |known| if is_low { known.min(value) } else { known.max(value) }));
            }
            if period > 0.0
                && let [Some(low), Some(high)] = &mut found
            {
                *high += ((*low - *high) / period).ceil() * period;
            }
            for k in 0..2 {
                ends[k] = found[k].unwrap_or(ends[k]);
            }
            if !ends.iter().all(|end| end.is_finite()) || period > 0.0 && found.contains(&None) {
                return Err(Error::broken("a face reaches endlessly far"));
            }
            range[axis] = ends;
        }
        let is_whole = turns.iter().all(|own| *own == [0; 2]);
        Ok(Laid { chart, loops, range, full, marks: Vec::new(), nudge: 0.0, is_led: Cell::new(false), is_whole })
    }

    /// The first and the last value of a parameter; at a tip the surface ends.
    fn reach(chart: &Chart, axis: usize) -> [f64; 2] {
        let mut ends = chart.ends(axis);
        if let (Surface::Cone { half_angle, .. }, 1) = (chart.surface(), axis) {
            ends[usize::from(*half_angle < 0.0)] = chart.tips[0].at;
        }
        ends
    }

    /// The area of the face, in mm².
    pub fn area(&self) -> Result<f64> {
        let surface = self.chart.surface();
        let [u, v] = self.range;
        if self.loops.is_empty() {
            return Ok(strips(surface, u, v[0], v[1]));
        }
        let around = [0, 1].map(|axis| self.loops.iter().any(|walks| turns(&self.chart, walks)[axis] != 0));
        // By the rule of Green: the way along one parameter times what the surface has between a line and the border
        let axis = usize::from(around[1]);
        if around == [true; 2] {
            return Err(Error::missing(
                "the area of a face whose borders wind around its surface in both directions",
                "body",
            ));
        }
        let other = 1 - axis;
        // On which side the measure begins matters where the face goes over a tip
        let net: i32 = self.loops.iter().map(|walks| turns(&self.chart, walks)[axis]).sum();
        let from_high = (net > 0) == (axis == 0) && net != 0;
        let base = self.range[other][usize::from(from_high)];
        let mut sum = 0.0;
        for walks in &self.loops {
            for (k, walk) in walks.iter().enumerate() {
                // At a tip the way goes on along the end of the surface
                let next = &walks[(k + 1) % walks.len()];
                if let Some((_, way)) = self.chart.jump(walk, next).filter(|jump| jump.0 == axis) {
                    let end = walk.end();
                    for (at, share) in GAUSS {
                        let mut place = end;
                        place[axis] += way * at;
                        let strip = unit_strip(surface, self.chart.inside(place)[axis], axis, base, end[other]);
                        sum += strip * way * share * if axis == 0 { -1.0 } else { 1.0 };
                    }
                }
            }
        }
        for walk in self.loops.iter().flatten() {
            let middle = values(&self.chart, std::slice::from_ref(walk), other);
            // The copy of the walk that lies in the range
            let period = self.chart.period[other];
            let turn = if period > 0.0 {
                let own = self.range[other];
                (((own[0] + own[1]) - (middle[0] + middle[1])) * 0.5 / period).round() * period
            } else {
                0.0
            };
            for pair in walk.places.windows(2) {
                let ((t0, a), (t1, b)) = (pair[0], pair[1]);
                let curve = &walk.curve;
                for (at, share) in GAUSS {
                    let t = t0 + (t1 - t0) * at;
                    let near = [a[0] + (b[0] - a[0]) * at, a[1] + (b[1] - a[1]) * at];
                    let [p, way, _] = curve.derivatives(t);
                    let place = self.chart.place(p, Some(near));
                    let [iu, iv] = self.chart.inside(place);
                    let there = surface.derivatives(iu, iv);
                    let Some(steps) = parts(there.u, there.v, way) else { continue };
                    let value = place[other] + turn;
                    let strip = unit_strip(surface, self.chart.inside(place)[axis], axis, base, value);
                    sum += if axis == 0 { -strip } else { strip } * steps[axis] * (t1 - t0) * share;
                }
            }
        }
        if self.is_whole {
            sum += strips(surface, u, v[0], v[1]);
        }
        Ok(sum)
    }
}

/// The lowest and the highest value of a parameter on some walks that follow each other.
fn values(chart: &Chart, walks: &[Walk], axis: usize) -> [f64; 2] {
    let mut ends = [f64::INFINITY, f64::NEG_INFINITY];
    let mut put = |x: f64| ends = [ends[0].min(x), ends[1].max(x)];
    for walk in walks {
        walk.places.iter().for_each(|place| put(place.1[axis]));
        // Where the way turns around between two places it reaches farther than both
        let pace = |t: f64, near: [f64; 2]| {
            let [p, way, _] = walk.curve.derivatives(t);
            let place = chart.place(p, Some(near));
            let [u, v] = chart.inside(place);
            let there = chart.surface().derivatives(u, v);
            parts(there.u, there.v, way).map(|steps| (steps[axis], place[axis]))
        };
        for pair in walk.places.windows(2) {
            let ((mut a, near), (mut b, far)) = (pair[0], pair[1]);
            let (Some((start, _)), Some((end, _))) = (pace(a, near), pace(b, far)) else { continue };
            if start * end >= 0.0 {
                continue;
            }
            for _ in 0..50 {
                let middle = (a + b) * 0.5;
                let Some((step, value)) = pace(middle, near) else { break };
                put(value);
                (a, b) = if step * start > 0.0 { (middle, b) } else { (a, middle) };
            }
        }
    }
    ends
}

/// The area that a loop encloses on the chart, positive when it runs counter-clockwise.
fn area_of(walks: &[Walk]) -> f64 {
    let places: Vec<[f64; 2]> = walks.iter().flat_map(|walk| walk.places.iter().map(|place| place.1)).collect();
    let first = places[0];
    let off = |p: [f64; 2]| [p[0] - first[0], p[1] - first[1]];
    let pairs = places.windows(2).map(|pair| (off(pair[0]), off(pair[1])));
    pairs.map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f64>() / 2.0
}

/// A way on a surface in steps of u and v.
fn parts(u: num::Vec3, v: num::Vec3, way: num::Vec3) -> Option<[f64; 2]> {
    let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
    let size = uu * vv - uv * uv;
    if size <= 1e-24 * uu * vv || size == 0.0 {
        return None;
    }
    let (a, b) = (way.dot(u), way.dot(v));
    Some([(a * vv - b * uv) / size, (b * uu - a * uv) / size])
}

/// The area of the surface between two u and two v.
fn strips(surface: &Surface, u: [f64; 2], from: f64, to: f64) -> f64 {
    let Surface::Spline(spline) = surface else { return surface.area((u[0], u[1]), (from, to)) };
    let along = |v: f64| integral(spline, 1, v, u[0], u[1]);
    pieces(&spline.knots_v, from, to)
        .iter()
        .flat_map(|&(a, b)| GAUSS.map(|(x, share)| along(a + (b - a) * x) * share * (b - a)))
        .sum()
}

/// The area of the surface beside a place of parameter `axis`, for each unit of it, between two values of the other one.
fn unit_strip(surface: &Surface, at: f64, axis: usize, from: f64, to: f64) -> f64 {
    let sign = if to < from { -1.0 } else { 1.0 };
    if let Surface::Spline(spline) = surface {
        return integral(spline, axis, at, from, to);
    }
    if axis == 0 {
        // The surface is the same all around
        return sign * surface.area((0.0, 1.0), (from, to));
    }
    // For a unit of v the strip is as long as the circle there
    let there = surface.derivatives(0.0, at);
    there.u.cross(there.v).length() * (to - from)
}

/// The integral of the size of the surface over the other parameter.
fn integral(spline: &SplineSurface, axis: usize, at: f64, from: f64, to: f64) -> f64 {
    let knots = if axis == 0 { &spline.knots_v } else { &spline.knots_u };
    let (first, last) = if axis == 0 { spline.domain_v() } else { spline.domain_u() };
    let size = |x: f64| {
        // A closed surface goes on behind its end
        let x = if x < first || x > last { first + (x - first).rem_euclid(last - first) } else { x };
        let there = if axis == 0 { spline.derivatives(at, x) } else { spline.derivatives(x, at) };
        there.u.cross(there.v).length()
    };
    let one =
        |&(a, b): &(f64, f64)| GAUSS.iter().map(|(x, share)| size(a + (b - a) * x) * share * (b - a)).sum::<f64>();
    pieces(knots, from, to).iter().map(one).sum()
}

/// From knot to knot between two values, which can lie beyond the ends of a closed surface.
fn pieces(knots: &[f64], from: f64, to: f64) -> Vec<(f64, f64)> {
    let (low, high) = (from.min(to), from.max(to));
    let period = knots[knots.len() - 1] - knots[0];
    let copies = [-period, 0.0, period].into_iter().flat_map(|by| knots.iter().map(move |knot| knot + by));
    let mut stops: Vec<f64> = copies.filter(|knot| *knot > low && *knot < high).collect();
    stops.dedup_by(|a, b| (*a - *b).abs() < 1e-12 * period);
    stops.insert(0, low);
    stops.push(high);
    let mut result: Vec<(f64, f64)> = stops.windows(2).map(|pair| (pair[0], pair[1])).collect();
    if to < from {
        result = result.into_iter().rev().map(|(a, b)| (b, a)).collect();
    }
    result
}
