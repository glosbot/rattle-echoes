// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A ball that rests against two sides of a body.

use super::super::missing;
use super::roll::Touch;
use body::{Body, Shapes, Topology};
use geom::{Curve, DISTANCE, Finder, Foot, Segment, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

/// A ball that touches both sides at these places, and the ways out of the body there.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    pub centre: Vec3,
    pub out: [Vec3; 2],
    pub touch: [Vec3; 2],
    pub radius: f64,
    /// The length walked on the edges, where the radius changes along them. Otherwise it is not used.
    pub at: f64,
}

/// Two faces beside each other at a smaller angle than this, in radians, are too close to one face for a ball. It is
/// known up to `CLOSE` from both of them, and so its place across them up to `CLOSE` through this angle: a tenth of what
/// the surface of a rounding may be off.
const FADED: f64 = 1e-4;

impl Place {
    /// The direction in which the centre can move while the ball keeps touching both sides.
    pub fn along(&self) -> Result<Vec3> {
        let across = self.out[0].cross(self.out[1]);
        if across.length() < FADED {
            return Err(missing("a rounding beside faces that almost go on into each other"));
        }
        across.unit().ok_or_else(|| Error::broken("a ball touches one place twice"))
    }
}

/// What finds the nearest place on each surface. It takes long to make, and the ball comes back to the same few surfaces.
#[derive(Default)]
pub(super) struct Finders<'a>(RefCell<BTreeMap<u32, Rc<Known<'a>>>>);

struct Known<'a> {
    finder: Finder<'a>,
    /// The surface as it goes on beyond its borders, made when a ball gets there. None where it does not go on.
    longer: OnceCell<Option<SplineSurface>>,
}

impl<'a> Finders<'a> {
    fn of(&self, surface: u32, net: &'a SplineSurface) -> Rc<Known<'a>> {
        let known = || Rc::new(Known { finder: net.finder(), longer: OnceCell::new() });
        self.0.borrow_mut().entry(surface).or_insert_with(known).clone()
    }
}

/// The surface with borders farther out: by its own width where it can go on so far, or by less.
fn longer(net: &SplineSurface, closed: [bool; 2]) -> Option<SplineSurface> {
    let mut found: Option<SplineSurface> = None;
    let ends = [net.domain_u(), net.domain_v()];
    for (k, end) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        if closed[k] {
            continue;
        }
        for part in [1.0, 0.25, 0.05] {
            let last = found.as_ref().unwrap_or(net);
            let mut ways = [last.domain_u(), last.domain_v()];
            let more = part * (ends[k].1 - ends[k].0);
            if end == 0 {
                ways[k].0 -= more
            } else {
                ways[k].1 += more
            }
            if let Ok(next) = last.longer(ways[0], ways[1]) {
                found = Some(next);
                break;
            }
        }
    }
    found
}

/// One side of the ball: a face, as far as its surface goes, or an edge.
pub(super) struct Side<'a> {
    kind: Kind<'a>,
    /// 1 where the ball lies in the air, -1 where it lies in the material.
    sign: f64,
}

enum Kind<'a> {
    Exact { surface: &'a Surface, reversed: bool },
    Spline { net: &'a SplineSurface, known: Rc<Known<'a>>, closed: [bool; 2], reversed: bool, last: Option<(f64, f64)> },
    Edge { curve: &'a Segment, last: Option<f64> },
}

impl<'a> Side<'a> {
    /// `outer` where the ball lies in the material.
    pub fn new(
        shapes: &'a Shapes,
        topology: &'a Topology,
        finders: &Finders<'a>,
        touch: Touch,
        outer: bool,
    ) -> Side<'a> {
        let kind = match touch {
            Touch::Edge(edge) => Kind::Edge { curve: &topology.edges[edge as usize].curve, last: None },
            Touch::Face(face) => {
                let face = &topology.faces[face as usize];
                let reversed = face.reversed;
                match &shapes.surfaces[face.surface as usize] {
                    Surface::Spline(net) => Kind::Spline {
                        net,
                        known: finders.of(face.surface, net),
                        closed: [net.is_closed_u(), net.is_closed_v()],
                        reversed,
                        last: None,
                    },
                    surface => Kind::Exact { surface, reversed },
                }
            }
        };
        Side { kind, sign: if outer { -1.0 } else { 1.0 } }
    }

    /// The parameters of the place that was looked at last.
    pub fn last(&self) -> Option<(f64, f64)> {
        match &self.kind {
            Kind::Exact { .. } => None,
            Kind::Spline { last, .. } => *last,
            Kind::Edge { last, .. } => last.map(|at| (at, 0.0)),
        }
    }

    /// The next place is looked for near these parameters, or without any everywhere.
    pub fn near(&mut self, at: Option<(f64, f64)>) {
        match &mut self.kind {
            Kind::Exact { .. } => {}
            Kind::Spline { last, .. } => *last = at,
            Kind::Edge { last, .. } => *last = at.map(|(at, _)| at),
        }
    }

    /// How far a place stands outside of this side, and the way out where the side is nearest. None where a surface has
    /// no direction.
    pub fn look(&mut self, p: Vec3) -> Option<(f64, Vec3)> {
        let (surface, reversed, u, v, distance) = match &mut self.kind {
            Kind::Edge { curve, last } => {
                let at = match (&curve.curve, *last) {
                    (Curve::Spline(spline), Some(at)) => spline.nearest_from(p, at),
                    _ => curve.nearest(p),
                };
                *last = Some(at);
                let away = p - curve.curve.point(at);
                return Some((away.length() * self.sign, away.unit()? * self.sign));
            }
            Kind::Exact { surface, reversed } => {
                let foot = surface.nearest(p);
                (*surface, *reversed, foot.u, foot.v, foot.distance)
            }
            Kind::Spline { net, known, closed, reversed, last } => {
                let foot = match *last {
                    None => known.finder.nearest(p),
                    Some((u, v)) => {
                        let foot = net.nearest_from(p, u, v);
                        // A walk stops at the seam of a closed surface. The other side of the seam goes on.
                        match beyond(net, *closed, foot.u, foot.v) {
                            None => foot,
                            Some((u, v)) => {
                                let other = net.nearest_from(p, u, v);
                                if other.distance.abs() < foot.distance.abs() { other } else { foot }
                            }
                        }
                    }
                };
                *last = Some((foot.u, foot.v));
                let (normal, distance) = match past(net, known, *closed, p, foot) {
                    Some((longer, foot)) => (longer.normal(foot.u, foot.v)?, foot.distance),
                    None => (net.normal(foot.u, foot.v)?, foot.distance),
                };
                return Some(if *reversed { (-distance, -normal) } else { (distance, normal) });
            }
        };
        let normal = surface.normal(u, v)?;
        Some(if reversed { (-distance, -normal) } else { (distance, normal) })
    }
}

/// Where a place lies beyond an open border of a surface, its nearest place would be on the border, and the way there not
/// square to the surface. So the surface goes on there, and this is the place on what it gets.
fn past<'a>(
    net: &SplineSurface,
    known: &'a Known,
    closed: [bool; 2],
    p: Vec3,
    foot: Foot,
) -> Option<(&'a SplineSurface, Foot)> {
    let at_end = |t: f64, (first, last): (f64, f64), closed: bool| !closed && (t <= first || t >= last);
    if !at_end(foot.u, net.domain_u(), closed[0]) && !at_end(foot.v, net.domain_v(), closed[1]) {
        return None;
    }
    let (on, normal) = net.point_and_normal(foot.u, foot.v);
    if (p - on).cross(normal?).length() < CLOSE {
        return None;
    }
    let longer = known.longer.get_or_init(|| longer(net, closed)).as_ref()?;
    let found = longer.nearest_from(p, foot.u, foot.v);
    (found.distance.abs() < foot.distance.abs()).then_some((longer, found))
}

/// The same place on the other side of the seam, when this one lies on it.
fn beyond(net: &SplineSurface, closed: [bool; 2], u: f64, v: f64) -> Option<(f64, f64)> {
    let other = |t: f64, (first, last): (f64, f64)| {
        if t <= first {
            last
        } else if t >= last {
            first
        } else {
            t
        }
    };
    let there =
        (if closed[0] { other(u, net.domain_u()) } else { u }, if closed[1] { other(v, net.domain_v()) } else { v });
    (there != (u, v)).then_some(there)
}

/// The centre is found when the distances are as exact as numbers allow.
const CLOSE: f64 = 1e-11;

/// Moves the centre from a guess until the ball touches both sides, inside the plane through `on` with this normal.
/// `reach` is how far outside of the body the centre lies: the radius, or less than 0 in the material. None when there
/// is no such place nearby.
pub(super) fn settle(sides: &mut [Side; 2], guess: Vec3, on: Vec3, normal: Vec3, reach: f64) -> Option<Place> {
    /// Each step is at most half a radius long. At a sharp edge the ball lies far away: 23 radii at 5 degrees.
    const STEPS: u32 = 100;
    let mut centre = guess;
    for _ in 0..STEPS {
        let (one, other) = (sides[0].look(centre)?, sides[1].look(centre)?);
        let out = [one.1, other.1];
        let short = [reach - one.0, reach - other.0, (on - centre).dot(normal)];
        if short.iter().all(|short| short.abs() < CLOSE) {
            return Some(Place {
                centre,
                out,
                touch: out.map(|out| centre - out * reach),
                radius: reach.abs(),
                at: 0.0,
            });
        }
        let across = [out[1].cross(normal), normal.cross(out[0]), out[0].cross(out[1])];
        let space = out[0].dot(across[0]);
        if space.abs() < 1e-6 {
            return None;
        }
        let step = (across[0] * short[0] + across[1] * short[1] + across[2] * short[2]) / space;
        // Far from the surfaces their directions change, and a whole step would lead past the place.
        let far = step.length() / (0.5 * reach.abs());
        centre = centre + if far > 1.0 { step / far } else { step };
    }
    None
}

/// The ball that touches one `side` near a guess and the other side as well. From the guess it moves up or down on the
/// face, square to `way`. Other than for `settle`, the centre may stand still or go back when the guess goes on.
pub(super) fn lean(sides: &mut [Side; 2], side: usize, guess: Vec3, way: Vec3, reach: f64) -> Option<Place> {
    let mut ball = |at: Vec3| {
        let (off, out) = sides[side].look(at)?;
        let touch = at - out * off;
        let centre = touch + out * reach;
        let (away, other) = sides[1 - side].look(centre)?;
        let (mut outs, mut touches) = ([out, other], [touch, centre - other * reach]);
        if side == 1 {
            outs.reverse();
            touches.reverse();
        }
        Some((away - reach, Place { centre, out: outs, touch: touches, radius: reach.abs(), at: 0.0 }))
    };
    let (mut off, first) = ball(guess)?;
    let up = first.out[side].cross(way).unit()?;
    let slope = first.out[1 - side].dot(up);
    if slope.abs() < 1e-6 {
        return None;
    }
    let (mut before, mut now) = (0.0, (-off / slope).clamp(-reach.abs(), reach.abs()));
    for _ in 0..40 {
        let (next, place) = ball(guess + up * now)?;
        if next.abs() < CLOSE {
            return Some(place);
        }
        if next == off {
            return None;
        }
        let further = (next * (now - before) / (next - off)).clamp(-reach.abs(), reach.abs());
        (before, now, off) = (now, now - further, next);
    }
    None
}

/// An error for a ball that runs into the body somewhere else than where it should touch it: into another face, or into a
/// hollow of its own face that is narrower than the ball. It may run into the surfaces `across`.
pub(super) fn fits(body: &Body, balls: impl Iterator<Item = (Vec3, f64)>, across: &[u32]) -> Result<()> {
    /// The facets of a hollow face stand this much in front of it.
    const SLACK: f64 = 1.5 * DISTANCE;
    let mut balls: Vec<(Vec3, f64)> = balls.collect();
    balls.sort_by(|a, b| a.0.z.total_cmp(&b.0.z));
    let widest = balls.iter().map(|(_, radius)| *radius).fold(0.0, f64::max);
    let (mut low, mut high) = (Vec3::new(1.0, 1.0, 1.0) * f64::INFINITY, Vec3::new(1.0, 1.0, 1.0) * -f64::INFINITY);
    for (centre, radius) in &balls {
        let around = Vec3::new(*radius, *radius, *radius);
        (low, high) = (least(low, *centre - around), most(high, *centre + around));
    }
    let apart = |low: Vec3, high: Vec3, a: Vec3, b: Vec3| {
        low.x > b.x || low.y > b.y || low.z > b.z || high.x < a.x || high.y < a.y || high.z < a.z
    };
    for (triangle, surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        if across.contains(surface) {
            continue;
        }
        let corners = triangle.map(|corner| body.mesh.points[corner as usize]);
        let (from, to) =
            (corners.into_iter().reduce(least).unwrap_or(low), corners.into_iter().reduce(most).unwrap_or(high));
        if apart(low, high, from, to) {
            continue;
        }
        let first = balls.partition_point(|(centre, _)| centre.z + widest < from.z);
        for (centre, radius) in balls[first..].iter().take_while(|(centre, _)| centre.z - widest <= to.z) {
            let around = Vec3::new(*radius, *radius, *radius);
            if !apart(*centre - around, *centre + around, from, to) && away(*centre, corners) < radius - SLACK {
                return Err(missing(
                    "a rounding whose ball runs into another part of the body, or into a narrow hollow",
                ));
            }
        }
    }
    Ok(())
}

fn least(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}

fn most(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}

/// How far a place is from a triangle.
fn away(p: Vec3, corners: [Vec3; 3]) -> f64 {
    let [a, b, c] = corners;
    if let Some(normal) = (b - a).cross(c - a).unit() {
        let inside = |a: Vec3, b: Vec3| normal.cross(b - a).dot(p - a) >= 0.0;
        if inside(a, b) && inside(b, c) && inside(c, a) {
            return (p - a).dot(normal).abs();
        }
    }
    let side = |a: Vec3, b: Vec3| {
        let way = b - a;
        let part = if way.dot(way) > 0.0 { ((p - a).dot(way) / way.dot(way)).clamp(0.0, 1.0) } else { 0.0 };
        (p - (a + way * part)).length()
    };
    side(a, b).min(side(b, c)).min(side(c, a))
}
