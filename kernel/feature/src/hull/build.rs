// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts the flat sides, the strips and what is left of balls and tubes together: faces, edges and corners.

use super::back::parts;
use super::carrier::{Carrier, Limit, Round, Shape};
use super::envelope::{Envelope, turned};
use super::facet::Side;
use super::roll::{Rolled, Strip};
use super::strip::{ONE, Track, made};
use super::whole::{Ring, faces_of};
use body::exact::{self, Loop};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::Arc;

/// The body while it is put together.
struct Builder<'a> {
    envelope: &'a Envelope,
    whole: exact::Body,
    /// Straight edges by their corners.
    lines: BTreeMap<[u32; 2], u32>,
    /// The corners on each bare circle, by their parameter from 0 to a whole turn, and its edges from each to the next.
    stops: BTreeMap<usize, Vec<(f64, u32)>>,
    arcs: BTreeMap<(usize, usize), u32>,
    /// The borders of the face on each ball and tube.
    rings: BTreeMap<usize, Vec<Ring>>,
}

/// The faces of a hull, around the origin of the envelope.
pub(super) fn build(envelope: &Envelope, rolled: &Rolled) -> Result<exact::Body> {
    let strips: Vec<Strip> = rolled.strips.iter().flat_map(|strip| parts(envelope, strip)).collect();
    let mut builder = Builder {
        envelope,
        whole: exact::Body { solid: true, ..exact::Body::default() },
        lines: BTreeMap::new(),
        stops: BTreeMap::new(),
        arcs: BTreeMap::new(),
        rings: BTreeMap::new(),
    };
    for place in rolled.facets.iter().flat_map(|facet| &facet.sides) {
        if let Side::Line { from, to, .. } = place {
            builder.corner(*from);
            builder.corner(*to);
        }
    }
    for strip in strips.iter().filter(|strip| !strip.closed) {
        for place in [strip.first, strip.last].concat() {
            builder.corner(place);
        }
    }
    builder.find_stops();
    builder.facets(rolled)?;
    builder.strips(&strips)?;
    builder.seams()?;
    builder.smooth_faces()?;
    builder.check()?;
    Ok(builder.whole)
}

fn side(edge: u32, forward: bool) -> exact::Side {
    exact::Side { edge, forward }
}

/// The same border walked the other way.
fn back(sides: &[exact::Side]) -> Vec<exact::Side> {
    sides.iter().rev().map(|s| side(s.edge, !s.forward)).collect()
}

/// The parameter of a point on a bare circle or ellipse.
fn parameter(round: &Round, p: Vec3) -> f64 {
    let local = round.frame.local(p);
    (local.y / round.radii[1]).atan2(local.x / round.radii[0])
}

impl Builder<'_> {
    fn corner(&mut self, p: Vec3) -> u32 {
        let known = self.whole.corners.iter().position(|corner| (*corner - p).length() <= ONE);
        known.unwrap_or_else(|| {
            self.whole.corners.push(p);
            self.whole.corners.len() - 1
        }) as u32
    }

    fn edge(&mut self, curve: Segment, start: u32, end: u32) -> u32 {
        self.whole.edges.push(exact::Edge { curve, start, end });
        self.whole.edges.len() as u32 - 1
    }

    fn face(&mut self, surface: Surface, loops: Vec<Loop>) {
        self.whole.faces.push(exact::Face { name: String::new(), color: None, surface, flipped: false, loops });
    }

    /// The straight edge between two corners; none when they are the same.
    fn line(&mut self, from: Vec3, to: Vec3) -> Vec<exact::Side> {
        let (start, end) = (self.corner(from), self.corner(to));
        if start == end {
            return Vec::new();
        }
        let key = [start.min(end), start.max(end)];
        let edge = self.lines.get(&key).copied().unwrap_or_else(|| {
            let [a, b] = key.map(|i| self.whole.corners[i as usize]);
            let way = b - a;
            let direction = way.unit().unwrap_or(Vec3::X);
            let curve = Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: way.length() };
            let edge = self.edge(curve, key[0], key[1]);
            self.lines.insert(key, edge);
            edge
        });
        vec![side(edge, start < end)]
    }

    /// Finds the corners on the bare circles.
    fn find_stops(&mut self) {
        for &i in &self.envelope.live {
            let Some(round) = self.envelope.carriers[i].round().filter(|round| round.tube == 0.0) else { continue };
            let on = |p: &Vec3| {
                let t = parameter(round, *p);
                ((round.point(t) - *p).length() <= ONE).then_some(t.rem_euclid(TAU))
            };
            let corners = self.whole.corners.iter().enumerate();
            let mut stops: Vec<(f64, u32)> = corners.filter_map(|(k, p)| Some((on(p)?, k as u32))).collect();
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
            self.stops.insert(i, stops);
        }
    }

    /// The edges of a bare circle between two parameters. A whole turn begins where it finds a corner.
    fn arc(&mut self, carrier: usize, from: f64, to: f64) -> Result<Vec<exact::Side>> {
        let lost = || Error::broken("a hull: a piece of a circle that does not end in a corner");
        let round = self.envelope.carriers[carrier].round().ok_or_else(lost)?;
        if self.stops.get(&carrier).is_none_or(Vec::is_empty) {
            let corner = self.corner(round.point(0.0));
            self.stops.insert(carrier, vec![(0.0, corner)]);
        }
        let stops = self.stops[&carrier].clone();
        let (count, forward) = (stops.len(), to > from);
        let is_turn = (to - from).abs() > TAU - 1e-7;
        let near = |t: f64| {
            let gap = |stop: &(f64, u32)| (round.point(stop.0) - round.point(t)).length();
            let best = (0..count).min_by(|a, b| gap(&stops[*a]).total_cmp(&gap(&stops[*b])));
            best.filter(|i| gap(&stops[*i]) <= 5.0 * ONE)
        };
        let (start, end) = if is_turn { (0, 0) } else { (near(from).ok_or_else(lost)?, near(to).ok_or_else(lost)?) };
        if start == end && !is_turn {
            return Ok(Vec::new());
        }
        let mut sides = Vec::new();
        let mut at = start;
        for _ in 0..count {
            // Each edge has the number of the corner at its lower end
            let next = if forward { (at + 1) % count } else { (at + count - 1) % count };
            let low = if forward { at } else { next };
            let edge = self.arcs.get(&(carrier, low)).copied().unwrap_or_else(|| {
                let (one, two) = (stops[low], stops[(low + 1) % count]);
                let far = if two.0 > one.0 { two.0 } else { two.0 + TAU };
                let edge = self.edge(round.segment(one.0, far), one.1, two.1);
                self.arcs.insert((carrier, low), edge);
                edge
            });
            sides.push(side(edge, forward));
            at = next;
            if at == end {
                return Ok(sides);
            }
        }
        Err(lost())
    }

    fn facets(&mut self, rolled: &Rolled) -> Result<()> {
        for facet in &rolled.facets {
            let mut border = Vec::new();
            for piece in &facet.sides {
                match *piece {
                    Side::Line { from, to, .. } => border.extend(self.line(from, to)),
                    Side::Arc { carrier, from, to } => {
                        let round = self.envelope.carriers[carrier].round();
                        let round = round.ok_or_else(|| Error::broken("a hull: a border that rests on nothing"))?;
                        if round.tube == 0.0 {
                            border.extend(self.arc(carrier, from, to)?);
                            continue;
                        }
                        // Where the plane leaves a tube
                        let origin = round.frame.origin + facet.normal * round.tube;
                        let lifted = Round { frame: Frame { origin, ..round.frame }, tube: 0.0, ..round.clone() };
                        let (start, end) = (self.corner(lifted.point(from)), self.corner(lifted.point(to)));
                        let edge = self.edge(lifted.segment(from, to), start, end);
                        border.push(side(edge, true));
                        let normals = vec![facet.normal; 2];
                        self.ring(carrier, vec![side(edge, false)], normals);
                    }
                }
            }
            if border.is_empty() {
                return Err(Error::broken("a hull: a flat side without a border"));
            }
            let origin = self.whole.corners[self.start(border[0]) as usize];
            let frame = Frame::around(origin, facet.normal);
            let frame = frame.ok_or_else(|| Error::broken("a hull: a flat side without a plane"))?;
            self.face(Surface::Plane { frame }, vec![Loop::Edges(border)]);
        }
        Ok(())
    }

    fn start(&self, side: exact::Side) -> u32 {
        let edge = &self.whole.edges[side.edge as usize];
        if side.forward { edge.start } else { edge.end }
    }

    fn end(&self, side: exact::Side) -> u32 {
        self.start(exact::Side { forward: !side.forward, ..side })
    }

    /// Keeps a piece of the border of the face on a ball or a tube.
    fn ring(&mut self, carrier: usize, sides: Vec<exact::Side>, normals: Vec<Vec3>) {
        if let [Some(first), Some(last)] = [sides.first(), sides.last()] {
            let ring = Ring { start: self.start(*first), end: self.end(*last), sides, normals };
            self.rings.entry(carrier).or_default().push(ring);
        }
    }

    fn strips(&mut self, strips: &[Strip]) -> Result<()> {
        for strip in strips {
            let made = made(self.envelope, strip)?;
            let mut tracks = Vec::new();
            for (number, track) in made.tracks.into_iter().enumerate() {
                let carrier = strip.pair[number];
                let sides = match track {
                    Track::Still(_) => Vec::new(),
                    Track::On(from, to) => self.arc(carrier, from, to)?,
                    Track::Free(curve) => {
                        let start = self.corner(strip.first[number]);
                        let end = if strip.closed { start } else { self.corner(strip.last[number]) };
                        if start == end && !strip.closed {
                            Vec::new()
                        } else {
                            vec![side(self.edge(curve, start, end), true)]
                        }
                    }
                };
                if self.envelope.carriers[carrier].is_smooth() && !sides.is_empty() {
                    let mut normals = strip.path.clone();
                    // The face on the first carrier lies behind the strip
                    let own = if number == 0 {
                        normals.reverse();
                        back(&sides)
                    } else {
                        sides.clone()
                    };
                    self.ring(carrier, own, normals);
                }
                tracks.push(sides);
            }
            let Some(surface) = made.surface else { continue };
            let [one, two] = &tracks[..] else { continue };
            let loops = if strip.closed {
                let mut loops = Vec::new();
                for (number, sides) in [one.clone(), back(two)].into_iter().enumerate() {
                    loops.push(if sides.is_empty() {
                        Loop::Corner(self.corner(strip.first[number]))
                    } else {
                        Loop::Edges(sides)
                    });
                }
                loops
            } else {
                let mut border = self.line(strip.first[1], strip.first[0]);
                border.extend(one);
                border.extend(self.line(strip.last[0], strip.last[1]));
                border.extend(back(two));
                vec![Loop::Edges(border)]
            };
            self.face(surface, loops);
        }
        Ok(())
    }

    /// Where a part of a ball or a tube ends without a strip: beside the circle around it, or beside another such part that
    /// goes on from it.
    fn seams(&mut self) -> Result<()> {
        for number in self.envelope.live.clone() {
            let carrier = &self.envelope.carriers[number];
            if !carrier.is_smooth() {
                continue;
            }
            for limit in carrier.limits() {
                self.seam(number, &limit)?;
            }
        }
        Ok(())
    }

    fn seam(&mut self, number: usize, limit: &Limit) -> Result<()> {
        let envelope = self.envelope;
        let carrier = &envelope.carriers[number];
        let out = 1.0 - limit.rest * limit.rest;
        let Some(frame) = Frame::around(limit.way * -limit.rest, limit.way).filter(|_| out > 1e-18) else {
            return Ok(());
        };
        let out = out.sqrt();
        // The part lies to the left of the way in which the angle grows, seen from outside
        let normal = |t: f64| {
            let (sin, cos) = t.sin_cos();
            frame.origin + (frame.x * cos + frame.y * sin) * out
        };
        let place = |t: f64| carrier.place(normal(t));
        let mut stops: Vec<(f64, u32)> = Vec::new();
        for (corner, p) in self.whole.corners.iter().enumerate() {
            if let Some(t) = nearest(&place, *p) {
                stops.push((t, corner as u32));
            }
        }
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let is_whole = stops.is_empty();
        if is_whole {
            stops.push((0.0, u32::MAX));
        }
        for i in 0..stops.len() {
            let (from, to) = (stops[i], stops[(i + 1) % stops.len()]);
            let far = if to.0 > from.0 { to.0 } else { to.0 + TAU };
            let middle = normal((from.0 + far) / 2.0);
            let (_, most) = envelope.winner(middle)?;
            if !carrier.has(middle) || most - carrier.reach(middle) > 1e-9 || far - from.0 < 1e-9 {
                continue;
            }
            let ends = if is_whole { [self.corner(place(0.0)); 2] } else { [from.1, to.1] };
            let normals: Vec<Vec3> = (0..=24).map(|k| normal(from.0 + (far - from.0) * f64::from(k) / 24.0)).collect();
            // What lies on the other side
            let beyond = (limit.way - middle * limit.way.dot(middle)).unit().unwrap_or(limit.way);
            let other = envelope.winner(turned(middle, -beyond, 1e-5))?.0;
            let beside = &envelope.carriers[other];
            if other == number || (beside.place(middle) - carrier.place(middle)).length() > 1e-5 {
                return Err(Error::broken("a hull: a part of a ball or a ring that ends beside nothing"));
            }
            match &beside.shape {
                Shape::Round(round) if round.tube == 0.0 => {
                    let [a, b, c] = [from.0, from.0 + (far - from.0) / 8.0, far].map(|t| parameter(round, place(t)));
                    // An eighth of the way shows the direction
                    let forward = (b - a).rem_euclid(TAU) < std::f64::consts::PI;
                    let width = if is_whole {
                        TAU
                    } else if forward {
                        (c - a).rem_euclid(TAU)
                    } else {
                        (a - c).rem_euclid(TAU)
                    };
                    let sides = self.arc(other, a, if forward { a + width } else { a - width })?;
                    self.ring(number, sides, normals);
                }
                _ if beside.is_smooth() => {
                    // Both have this end; one of them makes the edge
                    let own = beside
                        .limits()
                        .iter()
                        .any(|own| (own.way.dot(middle) + own.rest).abs() < 1e-8 && own.way.dot(limit.way) < 0.0);
                    if own && other < number {
                        continue;
                    }
                    let curve = track(carrier, limit, &place, from.0, far)?;
                    let edge = self.edge(curve, ends[0], ends[1]);
                    self.ring(number, vec![side(edge, true)], normals.clone());
                    self.ring(other, vec![side(edge, false)], normals.into_iter().rev().collect());
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// The faces on balls and tubes, from the pieces of their borders.
    fn smooth_faces(&mut self) -> Result<()> {
        let rings = std::mem::take(&mut self.rings);
        for &number in &self.envelope.live {
            let carrier = &self.envelope.carriers[number];
            let surface = match &carrier.shape {
                Shape::Ball { centre, radius } => {
                    Surface::Sphere { frame: Frame { origin: *centre, ..Frame::WORLD }, radius: *radius }
                }
                Shape::Round(round) if round.tube > 0.0 => {
                    Surface::Torus { frame: round.frame, major: round.radii[0], minor: round.tube }
                }
                _ => continue,
            };
            let Some(rings) = rings.get(&number) else {
                // Nothing beside it: the whole ball, or nothing of it at all
                if self.whole.faces.is_empty() && self.envelope.winner(Vec3::Z)?.0 == number {
                    self.face(surface, Vec::new());
                }
                continue;
            };
            for loops in faces_of(rings)? {
                self.face(surface.clone(), loops);
            }
        }
        Ok(())
    }

    /// Every edge has two faces, one on each side.
    fn check(&self) -> Result<()> {
        let mut uses = vec![[0; 2]; self.whole.edges.len()];
        for ring in self.whole.faces.iter().flat_map(|face| &face.loops) {
            if let Loop::Edges(sides) = ring {
                for side in sides {
                    uses[side.edge as usize][usize::from(side.forward)] += 1;
                }
                let follows = |(a, b): (&exact::Side, &exact::Side)| self.end(*a) == self.start(*b);
                if !sides.iter().zip(sides.iter().cycle().skip(1)).all(follows) {
                    return Err(Error::broken("a hull: a face whose border is open"));
                }
            }
        }
        if let Some(edge) = uses.iter().position(|uses| *uses != [1, 1]) {
            let p = self.whole.edges[edge].curve.start_point();
            let text = format!("a hull that does not close at {:.4} {:.4} {:.4}, around its middle", p.x, p.y, p.z);
            return Err(Error::broken(text));
        }
        Ok(())
    }
}

/// The curve on which a ball or a tube ends at a limit.
fn track(carrier: &Carrier, limit: &Limit, place: &dyn Fn(f64) -> Vec3, from: f64, to: f64) -> Result<Segment> {
    // A circle: always on a ball, and on a tube along its axis and across it
    let [a, b, c] = [0.0, 1.0, 2.0].map(|i| place(i * TAU / 3.0));
    let is_round = match &carrier.shape {
        Shape::Round(round) => {
            limit.way.cross(round.frame.z).length() < 1e-12
                || limit.way.dot(round.frame.z).abs() < 1e-12 && limit.rest.abs() < 1e-12
        }
        _ => true,
    };
    let circle = Curve::circle_through([a, b, c]).ok().filter(|_| is_round);
    if let Some(circle) = circle {
        let start = circle.nearest(place(from));
        let quarter = circle.nearest(place(from + (to - from) / 8.0));
        let forward = (quarter - start).rem_euclid(TAU) < std::f64::consts::PI;
        let end = if to - from > TAU - 1e-9 {
            TAU
        } else {
            let end = circle.nearest(place(to)) - start;
            if forward { end.rem_euclid(TAU) } else { (-end).rem_euclid(TAU) }
        };
        return Ok(Segment { curve: circle, start, end: if forward { start + end } else { start - end } });
    }
    let spline = Spline::along(to - from, &[], 3e-8, &|t| Ok(place(from + t)))?;
    let (start, end) = spline.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}

/// The angle at which a closed curve goes through a point.
fn nearest(place: &dyn Fn(f64) -> Vec3, p: Vec3) -> Option<f64> {
    const STEPS: u32 = 72;
    let gap = |t: f64| (place(t) - p).length();
    let width = TAU / f64::from(STEPS);
    let start = (0..STEPS).map(|i| f64::from(i) * width).min_by(|a, b| gap(*a).total_cmp(&gap(*b)))?;
    let (mut low, mut high) = (start - width, start + width);
    for _ in 0..80 {
        let (one, two) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        if gap(one) < gap(two) { high = two } else { low = one }
    }
    let t = (low + high) / 2.0;
    (gap(t) <= 2.0 * ONE).then(|| t.rem_euclid(TAU))
}
