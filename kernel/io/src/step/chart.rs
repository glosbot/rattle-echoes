// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A surface laid out flat, with u and v as its two axes, for borders that run around it.

use super::scene::Pieces;
use crate::exact::{Edge, Face, Loop, Side};
use geom::{Curve, Finder, Segment, SplineSurface, Surface};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, TAU};

/// Points this close together are one, in millimetres: the accuracy that `write` puts into a file.
const ONE: f64 = 1e-6;
/// Two places on a spline surface can both be the nearest one, though they are this far from a point, in millimetres.
const SAME_PLACE: f64 = 1e-5;
/// A place this near to a corner tells from where an edge comes to it, as a part of the edge.
const BEFORE: f64 = 1e-3;
/// No border goes on so far in one step, as a part of the width of the surface.
const JUMP: f64 = 0.2;

/// An edge that ends this close to the tip of a surface ends in it, in millimetres.
const TIP: f64 = 1e-5;
/// Two ways out of a tip this close are the same, as a part of a turn.
const BACK: f64 = 1e-6;

/// Lines on it have a `way`: 0 for one with a fixed u, 1 for one with a fixed v.
pub struct Chart<'a> {
    pub surface: &'a Surface,
    finder: Option<Finder<'a>>,
    /// The least and the largest u, and the same for v. Without end along a cylinder.
    pub range: [(f64, f64); 2],
    /// Whether the surface goes around as u grows, and as v grows.
    pub closed: [bool; 2],
}

/// A place on a border.
#[derive(Clone, Copy)]
pub struct Step {
    /// The number of the side that it is on.
    pub side: usize,
    /// Its place on the curve of that side.
    pub t: f64,
    /// u and v. They go on over a whole turn.
    pub at: [f64; 2],
}

impl<'a> Chart<'a> {
    /// `None` for a surface that does not go around. `near` is a point of the face, for the side of a cone and
    /// for the part of a ring that crosses its axis.
    pub fn new(surface: &'a Surface, near: Vec3) -> Option<Chart<'a>> {
        const TURN: (f64, f64) = (0.0, TAU);
        const ENDLESS: (f64, f64) = (f64::NEG_INFINITY, f64::INFINITY);
        let (range, closed) = match surface {
            Surface::Plane { .. } => return None,
            Surface::Cylinder { .. } => ([TURN, ENDLESS], [true, false]),
            Surface::Cone { radius, half_angle, .. } => {
                let tip = -radius / half_angle.tan();
                let side = if surface.nearest(near).v < tip { (ENDLESS.0, tip) } else { (tip, ENDLESS.1) };
                ([TURN, side], [true, false])
            }
            Surface::Sphere { .. } => ([TURN, (-FRAC_PI_2, FRAC_PI_2)], [true, false]),
            // The tube crosses the axis: the lemon or the apple, whose tips are poles like those of a sphere
            &Surface::Torus { major, minor, .. } if major < minor => {
                let tip = (-major / minor).acos();
                let is_lemon = major + minor * surface.nearest(near).v.cos() < 0.0;
                ([TURN, if is_lemon { (tip, TAU - tip) } else { (-tip, tip) }], [true, false])
            }
            Surface::Torus { .. } => ([TURN, TURN], [true, true]),
            Surface::Spline(_) => return Chart::of_spline(surface).filter(|chart| chart.closed.contains(&true)),
        };
        Some(Chart { surface, finder: None, range, closed })
    }

    /// Of a spline surface, whether it goes around or not. `None` for any other one.
    pub fn of_spline(surface: &'a Surface) -> Option<Chart<'a>> {
        let Surface::Spline(spline) = surface else { return None };
        Some(Chart {
            surface,
            finder: Some(spline.finder()),
            range: [spline.domain_u(), spline.domain_v()],
            closed: [spline.is_closed_u(), spline.is_closed_v()],
        })
    }

    pub fn place(&self, p: Vec3) -> [f64; 2] {
        let foot = self.finder.as_ref().map_or_else(|| self.surface.nearest(p), |finder| finder.nearest(p));
        let mut at = [foot.u, foot.v];
        if !self.closed[1] && matches!(self.surface, Surface::Torus { .. }) {
            let (low, high) = self.range[1];
            at[1] -= ((at[1] - (low + high) / 2.0) / TAU).round() * TAU;
        }
        at
    }

    /// The place just before the end of a side, or just behind its start. At a corner to which the surface comes twice it
    /// tells which of the two places the side has.
    pub fn beside(&self, pieces: &Pieces, side: Side, at_end: bool) -> [f64; 2] {
        let curve = &pieces.edges[side.edge as usize].curve;
        let (here, other) = if side.forward == at_end { (curve.end, curve.start) } else { (curve.start, curve.end) };
        self.place(curve.curve.point(here + (other - here) * BEFORE))
    }

    /// How far it is around the surface, in u or v.
    pub fn turn(&self, way: usize) -> f64 {
        self.range[way].1 - self.range[way].0
    }

    pub fn point(&self, way: usize, at: f64, along: f64) -> Vec3 {
        if way == 0 { self.surface.point(at, along) } else { self.surface.point(along, at) }
    }

    /// `None` where the line is only a point.
    pub fn line(&self, way: usize, at: f64, along: (f64, f64)) -> Option<Segment> {
        if way == 0 { Some(self.surface.line_at_u(at, along)) } else { self.surface.line_at_v(at, along) }
    }

    /// Where the lines of this way meet in a point at their lower (0) or upper (1) end: the tip of a cone, the pole of a
    /// sphere.
    pub fn pole(&self, way: usize, end: usize) -> Option<f64> {
        let (low, high) = self.range[1 - way];
        let along = [low, high][end];
        if self.closed[1 - way] || !along.is_finite() {
            return None;
        }
        let first = self.point(way, self.range[way].0, along);
        let part = |i: i32| self.point(way, self.range[way].0 + self.turn(way) * f64::from(i) / 4.0, along);
        (1..4).all(|i| (part(i) - first).length() < ONE).then_some(along)
    }

    /// All tips and poles: the way that goes around it, at which end of the other one it is, and the point.
    pub fn poles(&self) -> Vec<((usize, usize), Vec3)> {
        let ends = (0..2).filter(|&way| self.closed[way]).flat_map(|way| [(way, 0), (way, 1)]);
        let place = |(way, end)| Some(((way, end), self.point(way, self.range[way].0, self.pole(way, end)?)));
        ends.filter_map(place).collect()
    }

    /// The tip or pole in which a place lies.
    pub fn tip_at(&self, p: Vec3) -> Option<(usize, usize)> {
        self.poles().into_iter().find(|(_, tip)| (*tip - p).length() < TIP).map(|(which, _)| which)
    }

    /// How far a border goes around a tip, from the place where it comes to it to that where it leaves. There it has no
    /// length, but the face lies on its left, or on its right when it is `flipped`, and so it goes the one way and not the
    /// other. Up to a whole turn, which it is where the border goes back the same way.
    pub fn around_tip(&self, (way, end): (usize, usize), flipped: bool, from: f64, to: f64) -> f64 {
        let sign = if (end == 1) == (way == 0) { -1.0 } else { 1.0 };
        let (sign, turn) = (if flipped { -sign } else { sign }, self.turn(way));
        let far = ((to - from) * sign).rem_euclid(turn);
        sign * if far < BACK * turn || far > turn - BACK * turn { turn } else { far }
    }

    /// Follows a border of a face in small steps. The first and the last one are in the same place. In a tip or a pole
    /// there is a step to each side of it: all u are one place there.
    pub fn trace(&self, pieces: &Pieces, sides: &[Side], flipped: bool) -> Vec<Step> {
        let poles = self.poles();
        let tip_at = |p: Vec3| poles.iter().find(|(_, tip)| (*tip - p).length() < TIP).map(|(which, _)| *which);
        let mut steps: Vec<Step> = Vec::new();
        // The tip in which the border is, after each side
        let (mut tip, mut first_tip) = (None, None);
        for (number, side) in sides.iter().enumerate() {
            let mut own = self.along(pieces, number, *side);
            let last = own.len() - 1;
            let curve = &pieces.edges[side.edge as usize].curve.curve;
            let ends = [0, last].map(|i| tip_at(curve.point(own[i].t)));
            for (i, other, tip) in [(0, last, ends[0]), (last, 0, ends[1])] {
                if let Some((way, end)) = tip {
                    let beside = curve.point(own[i].t + (own[other].t - own[i].t) * BEFORE);
                    let next = own[if i == 0 { 1 } else { i - 1 }].at[way];
                    let at = self.place(beside)[way];
                    own[i].at[way] = at + ((next - at) / self.turn(way)).round() * self.turn(way);
                    own[i].at[1 - way] = [self.range[1 - way].0, self.range[1 - way].1][end];
                }
            }
            if let Some(before) = steps.last().copied() {
                let here = ends[0].filter(|_| ends[0] == tip);
                let mut to = own[0].at;
                for way in (0..2).filter(|&way| self.closed[way]) {
                    let turns = ((before.at[way] - to[way]) / self.turn(way)).round() * self.turn(way);
                    to[way] = match here {
                        Some(tip) if tip.0 == way => {
                            before.at[way] + self.around_tip(tip, flipped, before.at[way], to[way])
                        }
                        _ => to[way] + turns,
                    };
                    let off = to[way] - own[0].at[way];
                    own.iter_mut().for_each(|step| step.at[way] += off);
                }
                if here.is_some() {
                    steps.push(Step { at: to, ..before });
                }
            } else {
                first_tip = ends[0];
            }
            steps.extend(own);
            tip = ends[1];
        }
        if let (Some((way, end)), Some(first), Some(last)) = (tip, steps.first().copied(), steps.last().copied())
            && tip == first_tip
        {
            let mut at = last.at;
            at[way] += self.around_tip((way, end), flipped, last.at[way], first.at[way]);
            steps.push(Step { at, ..last });
        }
        steps
    }

    /// The steps along one side, which begin anywhere where the surface goes around.
    fn along(&self, pieces: &Pieces, number: usize, side: Side) -> Vec<Step> {
        let curve = &pieces.edges[side.edge as usize].curve;
        let (from, to) = if side.forward { (curve.start, curve.end) } else { (curve.end, curve.start) };
        let count = match &curve.curve {
            Curve::Line { .. } if self.finder.is_none() => 1,
            Curve::Line { .. } => 16,
            Curve::Circle { .. } | Curve::Ellipse { .. } => 4 + ((to - from).abs() / 0.1) as usize,
            Curve::Spline(spline) => (4 * spline.points.len()).clamp(64, 400),
        };
        let mut steps: Vec<Step> = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let t = if i == count { to } else { from + (to - from) * i as f64 / count as f64 };
            let mut at = self.place(curve.curve.point(t));
            for way in (0..2).filter(|&way| self.closed[way]) {
                if let Some(last) = steps.last() {
                    at[way] += ((last.at[way] - at[way]) / self.turn(way)).round() * self.turn(way);
                }
            }
            steps.push(Step { side: number, t, at });
        }
        if let Surface::Spline(spline) = self.surface {
            self.settle(spline, &curve.curve, &mut steps);
        }
        steps
    }

    /// Where a surface comes to the same corner twice, the ends of a side belong to the place that its other points lead
    /// to, and not to the other one.
    fn settle(&self, spline: &SplineSurface, curve: &Curve, side: &mut [Step]) {
        let last = side.len() - 1;
        for (end, inner) in [(0, 1), (last, last - 1)] {
            let (Step { t, at, .. }, from) = (side[end], side[inner].at);
            if (0..2).all(|way| self.closed[way] || (at[way] - from[way]).abs() < JUMP * self.turn(way)) {
                continue;
            }
            let p = curve.point(t);
            let foot = spline.nearest_from(p, from[0], from[1]);
            if foot.distance.abs() < (spline.point(at[0], at[1]) - p).length() + SAME_PLACE {
                side[end].at = [foot.u, foot.v];
            }
        }
    }

    /// How often a border runs around in this way.
    pub fn turns(&self, way: usize, steps: &[Step]) -> i32 {
        match steps {
            [first, .., last] if self.closed[way] => ((last.at[way] - first.at[way]) / self.turn(way)).round() as i32,
            _ => 0,
        }
    }
}

/// Whether u and v of a surface turn against its normal on this face. That is so on a lemon: the part of a ring that lies
/// across the axis, where the tube is thicker than the ring. A file tells the outside of a face by u and v.
pub fn is_across(face: &Face, edges: &[Edge]) -> bool {
    let Surface::Torus { major, minor, .. } = face.surface else { return false };
    minor > major && away(face, edges).is_some_and(|p| major + minor * face.surface.nearest(p).v.cos() < 0.0)
}

/// The place on the borders of a face on a ring that is farthest from the axis. In its tips a lemon meets the other part
/// of the ring, so this one tells which of them the face is on.
fn away(face: &Face, edges: &[Edge]) -> Option<Vec3> {
    let Surface::Torus { frame, .. } = face.surface else { return None };
    let sides = face.loops.iter().filter_map(|border| if let Loop::Edges(sides) = border { Some(sides) } else { None });
    let places = sides.flatten().flat_map(|side| {
        let Segment { curve, start, end } = &edges[side.edge as usize].curve;
        [0.0, 0.5, 1.0].map(|part| curve.point(start + (end - start) * part))
    });
    let out = |p: &Vec3| (*p - frame.origin).cross(frame.z).length();
    places.max_by(|a, b| out(a).total_cmp(&out(b)))
}

/// A point of a face that tells on which part of its surface it lies; see `Chart::new`.
pub fn beside(face: &Face, edges: &[Edge]) -> Option<Vec3> {
    let first = face.loops.iter().find_map(|border| if let Loop::Edges(sides) = border { sides.first() } else { None });
    away(face, edges).or_else(|| first.map(|side| edges[side.edge as usize].curve.start_point()))
}

/// The area that borders enclose together, as u and v measure it: counter-clockwise ones add to it.
pub fn area(traces: &[Vec<Step>]) -> f64 {
    let twice = |ends: &[Step]| {
        let [a, b] = [ends[0].at, ends[1].at];
        (b[1] - a[1]) * (a[0] + b[0])
    };
    traces.iter().flat_map(|steps| steps.windows(2)).map(twice).sum::<f64>() / 2.0
}
