// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bevels along curves that meet other bevels.
//!
//! `patch` gives the faces beside a chain new borders, and that takes a chain which meets no other one. Where two chains
//! meet in a corner, or where one has another size than the next, each gets a closed tool instead. Its cross-section
//! reaches from the line of the bevel, which is a little longer than the bevel, over the edge. A bevel crosses the faces
//! beside it at an angle, so `body` finds the exact borders when it cuts the tools away or joins them.
//!
//! In a corner whose edges all are outer ones, or all inner ones, a tool goes on straight beyond the end of its edge
//! until it has left the body, or the hollow. Lines and circles between simple faces go on as they are. That is chosen.
//!
//! In a corner of a pocket two outer edges meet an inner one, and at the foot of a block it is the other way round. There
//! the two bevels go on until they meet each other: `behind` one of them the tool of the other one is taken off.

use super::super::site::Sight;
use super::super::tool::closed;
use super::super::welded::welded;
use super::super::{SAME, agree, missing};
use super::ball::{Finders, Place, Side};
use super::band::{NEAR, measured};
use super::bevelled::{Chain, gap, named, plain, rings_of, section, wide};
use super::law::Law;
use super::roll::{Touch, Way};
use crate::BevelCorner;
use crate::checks::is_same;
use body::{Body, Mesh, Shapes, Topology};
use geom::{DISTANCE, Frame, SplineSurface, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::rc::Rc;
use std::sync::Arc;

/// Where a chain ends.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stop {
    /// Square to the edge, in a flat face with this surface.
    Step(u32),
    /// Behind the body.
    Beyond,
    /// Where it meets the bevel of the other edge of this kind at the corner.
    Mitre,
}

/// A chain with its two ends, in the order of the lengths walked.
struct Tube<'a, 'b> {
    way: Way<'a, 'b>,
    law: Rc<Law>,
    /// Each edge with its faces on the left and on the right, and the lengths where it begins and ends.
    parts: Vec<([u32; 2], [f64; 2])>,
    corners: [u32; 2],
    stops: [Stop; 2],
}

/// Bevels along chains that meet each other.
pub(crate) fn tubes(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    chains: &[Chain],
    corner: BevelCorner,
) -> Result<Body> {
    made(shapes, body, topology, chains, corner).map_err(named)
}

fn made(shapes: &mut Shapes, body: &Body, topology: &Topology, chains: &[Chain], corner: BevelCorner) -> Result<Body> {
    let mut rings = Vec::new();
    for chain in chains {
        rings.extend(rings_of(shapes, topology, std::slice::from_ref(chain))?);
    }
    let before = shapes.clone();
    let finders = Finders::default();
    let mut tubes = Vec::new();
    for ring in &rings {
        let way = Way { shapes: &before, topology, finders: &finders, ring };
        tubes.push(Tube::new(shapes, way)?);
    }
    for tube in &tubes {
        tube.fits(&tubes)?;
        for end in (0..2).filter(|end| tube.stops[*end] == Stop::Mitre) {
            partner(&tubes, &tubes, tube, tube.corners[end])?;
        }
    }
    let tips = tips(shapes, topology, &tubes, corner)?;
    let air = shapes.surfaces.len() as u32;
    let mut last = Err(missing("a bevel that goes on into another part of the body behind the end of its edge"));
    // The shortest way out of the body is the one that runs into nothing else
    for more in [1.0, 2.0, 4.0, 8.0] {
        let mut own = shapes.clone();
        own.surfaces.push(Surface::Plane { frame: Frame::WORLD });
        let mut tools = Vec::new();
        let mut skins = Vec::new();
        for tube in &tubes {
            skins.push(tube.skin(&mut own, more)?);
        }
        for (tube, skin) in tubes.iter().zip(&skins) {
            let mut tool = tube.tool(skin, air)?;
            for end in (0..2).filter(|end| tube.stops[*end] == Stop::Mitre) {
                let (other, rows, other_end) = partner(&tubes, &skins, tube, tube.corners[end])?;
                tool = body::cut(&own, &tool, &[&other.behind(rows, other_end, air, more)?])?;
            }
            tools.push((tube.way.ring.outer, tool));
        }
        for tip in &tips {
            tools.push((tip.outer, over(tip, air, more)?));
        }
        let of = |outer: bool| tools.iter().filter(move |tool| tool.0 == outer).map(|tool| &tool.1);
        let mut result = body.clone();
        if of(false).next().is_some() {
            result = body::join(&own, &std::iter::once(body).chain(of(false)).collect::<Vec<_>>())?;
        }
        result = body::cut(&own, &result, &of(true).collect::<Vec<_>>())?;
        if !result.mesh.surfaces.contains(&air) {
            result.mesh.check().map_err(|why| Error::broken(format!("a bevel: {why}")))?;
            *shapes = own;
            last = if tips.is_empty() { Ok(result) } else { welded(shapes, result) };
            break;
        }
    }
    last
}

impl<'a, 'b> Tube<'a, 'b> {
    fn new(shapes: &mut Shapes, way: Way<'a, 'b>) -> Result<Tube<'a, 'b>> {
        let (ring, topology) = (way.ring, way.topology);
        let law = ring.law.clone().ok_or_else(|| Error::broken("a bevel without a size"))?;
        way.start()?;
        let mut parts = Vec::new();
        for ((edge, _), faces) in ring.edges.iter().zip(&ring.faces) {
            let lengths = law.lengths(*edge).ok_or_else(|| Error::broken("an edge is not on its chain"))?;
            parts.push((*faces, lengths));
        }
        parts.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        let ends = [parts[0].1[0], parts[parts.len() - 1].1[1]];
        let (Some(one), Some(other)) = (ring.corner(topology, 0), ring.corner(topology, 1)) else {
            return Err(missing("a bevel around a closed edge that meets other bevels"));
        };
        let from = law.at(ends[0]).ok_or_else(|| Error::broken("an edge stands still"))?.0;
        let near = |corner: u32| (topology.corners[corner as usize] - from).length();
        let corners = if near(one) <= near(other) { [one, other] } else { [other, one] };
        let mut stops = [Stop::Beyond; 2];
        for (end, stop) in stops.iter_mut().enumerate() {
            let (point, along) = law.at(ends[end]).ok_or_else(|| Error::broken("an edge stands still"))?;
            let away = if end == 0 { along } else { -along };
            *stop = match goes_on(&way, corners[end], away)? {
                Going::On => {
                    let frame = Frame::around(point, away).ok_or_else(|| Error::broken("an edge has no way"))?;
                    Stop::Step(shapes.number(Surface::Plane { frame }))
                }
                Going::Out => Stop::Beyond,
                Going::Against => Stop::Mitre,
            };
        }
        Ok(Tube { way, law, parts, corners, stops })
    }

    fn ends(&self) -> [f64; 2] {
        [self.parts[0].1[0], self.parts[self.parts.len() - 1].1[1]]
    }

    fn sides(&self, part: usize) -> [Side<'a>; 2] {
        self.way.sides(self.parts[part].0.map(Touch::Face))
    }

    /// The bevel at a length walked, also beyond the ends.
    fn place(&self, sides: &mut [Side; 2], part: usize, length: f64) -> Result<Place> {
        let size = self.law.bevel.ok_or_else(|| Error::broken("a bevel without a size"))?;
        let sign = self.way.ring.sign();
        let lost = || Error::refused("a face beside the edge bends back before the bevel ends on it");
        let [low, high] = self.ends();
        // They are asked for places far from each other, and would look near the last one
        sides.iter_mut().for_each(|side| side.near(None));
        let inside = length.clamp(low, high);
        if inside == length || self.goes_on_as_it_is(part) {
            return size.place(&self.law, sides, length, sign).ok_or_else(lost);
        }
        let place = size.place(&self.law, sides, inside, sign).ok_or_else(lost)?;
        let (_, along) = self.law.at(inside).ok_or_else(lost)?;
        let moved = along * (length - inside);
        Ok(Place { centre: place.centre + moved, touch: place.touch.map(|p| p + moved), at: length, ..place })
    }

    /// Lines and circles beside faces that have no end of their own.
    fn goes_on_as_it_is(&self, part: usize) -> bool {
        let (shapes, topology) = (self.way.shapes, self.way.topology);
        let simple = |face: &u32| {
            let surface = topology.faces[*face as usize].surface;
            !matches!(shapes.surfaces[surface as usize], Surface::Spline(_))
        };
        self.law.simple(self.parts[part].1) && self.parts[part].0.iter().all(simple)
    }

    /// Refuses a bevel that leaves a face beside it where no other bevel takes that part of the face away. At an end in
    /// a corner it may leave the face over the next border: there it goes on into the air, or into the face behind.
    fn fits(&self, all: &[Tube<'a, '_>]) -> Result<()> {
        const PLACES: u32 = 24;
        let mut out = [Vec::new(), Vec::new()];
        for (number, (faces, [low, high])) in self.parts.iter().enumerate() {
            let mut sides = self.sides(number);
            for step in 0..PLACES {
                let length = low + (high - low) * (f64::from(step) + 0.5) / f64::from(PLACES);
                let place = self.place(&mut sides, number, length)?;
                for side in 0..2 {
                    let p = place.touch[side];
                    let taken = |other: &Tube<'a, '_>| !is_same(self, other) && other.covers(p);
                    out[side].push(!self.way.inside(faces[side], p)? && !all.iter().any(taken));
                }
            }
        }
        for out in &out {
            let from = if self.stops[0] == Stop::Beyond { out.iter().take_while(|out| **out).count() } else { 0 };
            let to = if self.stops[1] == Stop::Beyond { out.iter().rev().take_while(|out| **out).count() } else { 0 };
            if from + to >= out.len() || out[from..out.len() - to].contains(&true) {
                return Err(wide(&self.way.ring.edges));
            }
        }
        Ok(())
    }

    /// Does this bevel take a place away, or lie at it?
    fn covers(&self, p: Vec3) -> bool {
        let Some(length) = self.law.near(p) else { return false };
        let part = self.parts.iter().position(|(_, [_, high])| length <= *high).unwrap_or(self.parts.len() - 1);
        let place = self.place(&mut self.sides(part), part, length);
        place.is_ok_and(|place| gap(&place, p).is_some_and(|(off, _)| off > -SAME))
    }

    /// The size of the bevel at an end.
    fn size(&self, end: usize) -> Result<f64> {
        let part = if end == 0 { 0 } else { self.parts.len() - 1 };
        let place = self.place(&mut self.sides(part), part, self.ends()[end])?;
        Ok((place.touch[0] - place.touch[1]).length().max(place.radius))
    }

    /// The cross-sections of the tool. `more` says how far it goes on beyond a corner, in sizes of the bevel.
    fn skin(&self, shapes: &mut Shapes, more: f64) -> Result<Vec<Cross>> {
        let last = self.parts.len() - 1;
        let mut skin = Vec::new();
        for (number, (_, own)) in self.parts.iter().enumerate() {
            let mut lengths = *own;
            for (end, part) in [(0, 0), (1, last)] {
                if number == part && !matches!(self.stops[end], Stop::Step(_)) {
                    lengths[end] += self.size(end)? * more * if end == 0 { -1.0 } else { 1.0 };
                }
            }
            let mut sides = self.sides(number);
            let mut marks = vec![lengths[0], own[0], own[1], lengths[1]];
            marks.dedup();
            let surface = shapes.number(self.surface(&mut sides, number, &marks)?);
            let rows = self.rows(&mut sides, number, &marks)?;
            // The first one is the last one of the part before
            let rows = rows.into_iter().skip(usize::from(number > 0));
            skin.extend(rows.map(|(length, around)| Cross { length, part: number, surface, around }));
        }
        Ok(skin)
    }

    /// The closed tool.
    fn tool(&self, skin: &[Cross], air: u32) -> Result<Body> {
        block(skin, self.stops.map(|stop| if let Stop::Step(surface) = stop { surface } else { air }), air, false)
    }

    /// What lies behind the bevel near one of its ends, seen from the edge: between the two faces beside it.
    fn behind(&self, skin: &[Cross], end: usize, air: u32, more: f64) -> Result<Body> {
        let size = self.size(end)?;
        let near = |cross: &Cross| (cross.length - self.ends()[end]).abs() < 3.0 * more * size;
        // With the first one that is farther away: a straight bevel has none between its ends
        let count = |far: Option<usize>| far.map_or(skin.len(), |far| far + 1);
        let mut found = if end == 0 {
            skin[..count(skin.iter().position(|cross| !near(cross)))].to_vec()
        } else {
            skin[skin.len() - count(skin.iter().rev().position(|cross| !near(cross)))..].to_vec()
        };
        let mut sides: Vec<[Side; 2]> = (0..self.parts.len()).map(|part| self.sides(part)).collect();
        for cross in &mut found {
            let place = self.place(&mut sides[cross.part], cross.part, cross.length)?;
            let edge = place.touch[0] + place.touch[1] - place.centre;
            for side in 0..2 {
                let away = place.touch[side] - edge;
                let away = away - place.out[side] * away.dot(place.out[side]);
                let away = away.unit().ok_or_else(|| Error::broken("a bevel has no width"))?;
                cross.around[3 - side] = cross.around[side] + away * (3.0 * more * size);
            }
        }
        block(&found, [air; 2], air, true)
    }

    /// The surface of the bevel beside one edge, a little wider than the bevel.
    fn surface(&self, sides: &mut [Side; 2], part: usize, marks: &[f64]) -> Result<Surface> {
        const FIRST: usize = 8;
        const MOST: usize = 4000;
        let mut lengths: Vec<f64> = Vec::new();
        for pair in marks.windows(2) {
            lengths.extend((0..2 * FIRST).map(|k| pair[0] + (pair[1] - pair[0]) * k as f64 / (2 * FIRST) as f64));
        }
        lengths.push(marks[marks.len() - 1]);
        let mut beside = f64::INFINITY;
        while lengths.len() <= 2 * MOST {
            let places = lengths.iter().map(|at| self.place(sides, part, *at)).collect::<Result<Vec<Place>>>()?;
            if let Some(band) = plain(self.way.ring, &self.law, &places, false) {
                return Ok(band.surface);
            }
            let lines = places.iter().step_by(2).map(|place| Ok(section(self.line(place)?)));
            let surface = SplineSurface::through(&lines.collect::<Result<Vec<_>>>()?, false, None, None);
            let surface = surface.map_err(|why| Error::broken(format!("a bevel: {why}")))?;
            let off = measured(&surface, &places, true);
            beside = off.iter().copied().fold(0.0, f64::max);
            if beside <= NEAR {
                return Ok(Surface::Spline(Arc::new(surface)));
            }
            let mut finer = Vec::new();
            for (between, off) in lengths.windows(3).step_by(2).zip(off) {
                let [from, middle, to] = [between[0], between[1], between[2]];
                finer.push(from);
                if off > NEAR {
                    finer.extend([(from + middle) / 2.0, middle, (middle + to) / 2.0]);
                } else {
                    finer.push(middle);
                }
            }
            finer.push(lengths[lengths.len() - 1]);
            lengths = finer;
        }
        Err(missing(&format!("a bevel whose surface comes no closer to it than {beside:.1e} mm")))
    }

    /// The line of the bevel, longer at both ends, so that it comes out of the facets of round faces.
    fn line(&self, place: &Place) -> Result<[Vec3; 2]> {
        const OUT: f64 = 0.02;
        let [from, to] = place.touch;
        let way = (to - from).unit().ok_or_else(|| Error::broken("a bevel has no width"))?;
        let (_, up) = gap(place, from).ok_or_else(|| Error::broken("a bevel has no width"))?;
        // The sine between the bevel and each face
        let steep = place.out.map(|out| (1.0 - out.dot(up).powi(2)).max(1e-4).sqrt());
        let more = steep.map(|steep| (OUT / steep).max(0.05 * (to - from).length()));
        Ok([from - way * more[0], to + way * more[1]])
    }

    /// The four corners of the cross-section: both ends of the line, and two places over the edge.
    fn around(&self, place: &Place) -> Result<[Vec3; 4]> {
        /// The sides of the tool lean away from the faces by this angle at most.
        const LEAN: f64 = 0.1;
        let none = || Error::broken("a bevel has no width");
        let [from, to] = self.line(place)?;
        let way = (to - from).unit().ok_or_else(none)?;
        let (_, up) = gap(place, from).ok_or_else(none)?;
        let edge = place.touch[0] + place.touch[1] - place.centre;
        let flat = |v: Vec3| Vec2::new(v.dot(way), v.dot(up));
        let angle = |side: usize| {
            // Seen from this end the other one lies along x
            let turned = |v: Vec2| if side == 0 { v } else { Vec2::new(-v.x, v.y) };
            let over = turned(flat(edge - place.touch[side]));
            let out = turned(flat(place.out[side]));
            let mut along = Vec2::new(out.y, -out.x);
            if along.dot(over) < 0.0 {
                along = along * -1.0;
            }
            over.y.atan2(over.x).max(along.y.atan2(along.x))
        };
        let angles = [angle(0), angle(1)];
        let lean = LEAN.min((std::f64::consts::PI - angles[0] - angles[1]).max(0.0) / 4.0);
        let angles = angles.map(|angle| (angle + lean).min(std::f64::consts::PI - 0.05));
        let (width, high) = ((to - from).length(), flat(edge - from).y);
        // Where the two sides meet
        let sum = angles[0] + angles[1];
        let meet = width * angles[0].sin() * angles[1].sin() / sum.sin();
        let most = 2.0 * high + width;
        let height = if sum < std::f64::consts::PI - 1e-3 { (high + (meet - high) / 2.0).min(most) } else { most };
        let at = |side: usize| height * angles[side].cos() / angles[side].sin();
        Ok([from, to, to - way * at(1) + up * height, from + way * at(0) + up * height])
    }

    /// Cross-sections so close that the triangles between them lie near enough at the bevel.
    fn rows(&self, sides: &mut [Side; 2], part: usize, marks: &[f64]) -> Result<Vec<(f64, [Vec3; 4])>> {
        const MOST: usize = 20_000;
        const CLOSE: f64 = 0.8 * DISTANCE;
        let mut row = |length: f64| self.around(&self.place(sides, part, length)?);
        let mut left: Vec<(f64, [Vec3; 4])> = Vec::new();
        for mark in marks.iter().rev() {
            left.push((*mark, row(*mark)?));
        }
        let first = left.pop().ok_or_else(|| Error::broken("a bevel has no length"))?;
        let mut done = vec![first];
        while let Some(next) = left.pop() {
            let last = done[done.len() - 1];
            let middle = (last.0 + next.0) / 2.0;
            let between = row(middle)?;
            let off = |k: usize| (between[k] - (last.1[k] + next.1[k]) / 2.0).length();
            // The middles of the two diagonals between them; what lies along the strip is no gap
            let (one, other) = (next.1[1] - last.1[0], next.1[0] - last.1[1]);
            let apart = ((last.1[0] + next.1[1]) - (last.1[1] + next.1[0])) / 4.0;
            let turned = one.cross(other).unit().map_or(apart.length(), |across| apart.dot(across).abs());
            if off(0).max(off(1)) + turned < CLOSE && off(2).max(off(3)) < 10.0 * CLOSE {
                done.push(next);
                continue;
            }
            if done.len() + left.len() > MOST {
                return Err(missing("a bevel along an edge that bends too sharply"));
            }
            left.extend([next, (middle, between)]);
        }
        Ok(done)
    }
}

/// One cross-section of a tool: both ends of the line of the bevel, and two places over the edge.
#[derive(Clone, Copy, Debug)]
struct Cross {
    length: f64,
    part: usize,
    /// The surface of the bevel between this one and the one before.
    surface: u32,
    around: [Vec3; 4],
}

/// The body between cross-sections. `turned` where they go around the other way.
fn block(skin: &[Cross], caps: [u32; 2], air: u32, turned: bool) -> Result<Body> {
    let mut mesh = Mesh::default();
    for (number, cross) in skin.iter().enumerate() {
        let first = mesh.points.len() as u32;
        mesh.points.extend(cross.around);
        if number == 0 {
            continue;
        }
        for side in 0..4u32 {
            let (a, b) = (first - 4 + side, first - 4 + (side + 1) % 4);
            mesh.triangles.extend([[a, b, b + 4], [a, b + 4, a + 4]]);
            mesh.surfaces.extend([if side == 0 { cross.surface } else { air }; 2]);
        }
    }
    let first = (mesh.points.len() as u32).checked_sub(8).ok_or_else(|| Error::broken("a bevel without a length"))? + 4;
    mesh.triangles.extend([[0, 2, 1], [0, 3, 2], [first, first + 1, first + 2], [first, first + 2, first + 3]]);
    mesh.surfaces.extend([caps[0], caps[0], caps[1], caps[1]]);
    if turned {
        mesh.triangles.iter_mut().for_each(|triangle| triangle.swap(1, 2));
    }
    closed(mesh)
}

/// The other bevel that ends in this corner of a pocket, what belongs to it in `with`, and which end it is.
fn partner<'t, 'a, 'b, T>(
    tubes: &'t [Tube<'a, 'b>],
    with: &'t [T],
    own: &Tube<'a, 'b>,
    corner: u32,
) -> Result<(&'t Tube<'a, 'b>, &'t T, usize)> {
    let none =
        || missing("a bevel along an ellipse or a spline that ends in a corner of a pocket without another one there");
    let mut found = tubes.iter().zip(with).filter(|(tube, _)| !is_same(*tube, own)).filter_map(|(tube, with)| {
        let end = (0..2).find(|end| tube.corners[*end] == corner && tube.stops[*end] == Stop::Mitre)?;
        Some((tube, with, end))
    });
    found.next().ok_or_else(none)
}

/// How the way goes on at a corner.
enum Going {
    /// The edge goes on smoothly.
    On,
    /// All edges there are of the same kind.
    Out,
    /// Besides its own and one other edge of the same kind there are edges of the other kind, as in a pocket.
    Against,
}

fn goes_on(way: &Way, corner: u32, away: Vec3) -> Result<Going> {
    let (topology, ring) = (way.topology, way.ring);
    let (mut alike, mut others) = (0, 0);
    for (number, edge) in topology.edges.iter().enumerate() {
        let Some(at) = edge.corners.and_then(|ends| ends.iter().position(|own| *own == corner)) else { continue };
        let at = if at == 0 { edge.curve.start } else { edge.curve.end };
        let sight = Sight::new(way.shapes, topology, number as u32, at)?;
        let along = edge.curve.curve.tangent(at).ok_or_else(|| Error::broken("an edge stands still"))?;
        let own = ring.edges.iter().any(|(own, _)| *own == number as u32);
        let same = sight.outer() == ring.outer && !sight.smooth();
        if !own && same && (agree(along, away) || agree(along, -away)) {
            let leaves = if (at == edge.curve.start) == (edge.curve.end >= edge.curve.start) { along } else { -along };
            if agree(leaves, -away) {
                return Ok(Going::On);
            }
        }
        *(if same { &mut alike } else { &mut others }) += 1;
    }
    match (alike, others) {
        (_, 0) => Ok(Going::Out),
        (2, 1) => Ok(Going::Against),
        _ => {
            Err(missing("bevels along an ellipse or a spline that meet others in a corner with inner and outer edges"))
        }
    }
}

/// A flat face in a corner where three bevels meet.
struct Tip {
    outer: bool,
    corner: Vec3,
    /// Its surface.
    flat: u32,
    /// Where two of the bevels meet on a face.
    points: [Vec3; 3],
}

fn tips(shapes: &mut Shapes, topology: &Topology, tubes: &[Tube], kind: BevelCorner) -> Result<Vec<Tip>> {
    let mut found = Vec::new();
    for corner in 0..topology.corners.len() as u32 {
        let at = |tube: &Tube, end: usize| tube.corners[end] == corner && tube.stops[end] == Stop::Beyond;
        let ends: Vec<(&Tube, usize)> =
            tubes.iter().flat_map(|tube| [(tube, 0), (tube, 1)]).filter(|(tube, end)| at(tube, *end)).collect();
        let has = |edge: &&body::Edge| edge.corners.is_some_and(|ends| ends.contains(&corner));
        if kind == BevelCorner::Mitre || ends.len() < 3 || topology.edges.iter().filter(has).count() > ends.len() {
            continue;
        }
        let (&[a, b, c], BevelCorner::Tip) = (ends.as_slice(), kind) else {
            return Err(missing("a soft corner, or one of more than three, of bevels along an ellipse or a spline"));
        };
        let points = [meeting(a, b)?, meeting(b, c)?, meeting(c, a)?];
        let outer = a.0.way.ring.outer;
        let tip = topology.corners[corner as usize];
        let mut normal = (points[1] - points[0]).cross(points[2] - points[0]);
        if ((tip - points[0]).dot(normal) > 0.0) != outer {
            normal = -normal;
        }
        let frame = Frame::new(points[0], normal, points[1] - points[0]);
        let frame = frame.ok_or_else(|| Error::broken("the points of a corner are in one line"))?;
        found.push(Tip { outer, corner: tip, flat: shapes.number(Surface::Plane { frame }), points });
    }
    Ok(found)
}

/// Where two bevels meet on the face between them.
fn meeting((one, one_end): (&Tube, usize), (other, other_end): (&Tube, usize)) -> Result<Vec3> {
    let far = || missing("a corner of three bevels that do not meet on a face between them");
    let part = |tube: &Tube, end: usize| if end == 0 { 0 } else { tube.parts.len() - 1 };
    let (a, b) = (part(one, one_end), part(other, other_end));
    let (own, others) = (one.parts[a].0, other.parts[b].0);
    let left = own.iter().position(|face| others.contains(face)).ok_or_else(far)?;
    let right = others.iter().position(|face| *face == own[left]).ok_or_else(far)?;
    let (mut first, mut second) = (one.sides(a), other.sides(b));
    let mut p = |s: f64| one.place(&mut first, a, s).map(|place| place.touch[left]);
    let mut q = |t: f64| other.place(&mut second, b, t).map(|place| place.touch[right]);
    let (mut s, mut t) = (one.ends()[one_end], other.ends()[other_end]);
    for _ in 0..60 {
        const STEP: f64 = 1e-5;
        let (here, there) = (p(s)?, q(t)?);
        let off = there - here;
        if off.length() < 1e-9 {
            return Ok(here);
        }
        let along = (p(s + STEP)? - p(s - STEP)?) / (2.0 * STEP);
        let back = (q(t + STEP)? - q(t - STEP)?) / (2.0 * STEP);
        let (x, y, z) = (along.dot(along), along.dot(back), back.dot(back));
        let space = x * z - y * y;
        if space < 1e-6 * x * z {
            return Err(far());
        }
        let (u, v) = (off.dot(along), off.dot(back));
        s += (u * z - v * y) / space;
        t += (u * y - v * x) / space;
    }
    Err(far())
}

/// What a flat face takes away over a corner. The bevels beside it may bend a little beyond the straight sides of its
/// triangle, so the tool is larger; beyond the triangle there is nothing that the bevels leave. In a pointed corner it has
/// to be larger still.
fn over(tip: &Tip, air: u32, more: f64) -> Result<Body> {
    const LARGER: f64 = 0.25;
    let middle = (tip.points[0] + tip.points[1] + tip.points[2]) / 3.0;
    let larger = |p: Vec3| p + (p - middle) * (LARGER * more);
    let [a, b, c] = tip.points.map(larger);
    let surfaces = vec![tip.flat, air, air, air];
    let triangles = vec![[1, 2, 3], [0, 2, 1], [0, 3, 2], [0, 1, 3]];
    closed(Mesh { points: vec![larger(larger(tip.corner)), a, b, c], triangles, surfaces })
}
