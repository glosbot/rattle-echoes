// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A skin that goes round the edges from which its faces part: outer ones outside of a solid, inward ones inside.
//!
//! All places of such a skin are as far from the edge as the faces have moved. So around an edge it is a piece of a
//! cylinder or ring with this radius, and around a corner a piece of a ball. There are two ways to it:
//! - `skin` builds it from the solid itself: each face ends where its border goes along its own normals, and what lies
//!   between two or more of them is new. That holds for lines and circles, for corners at which all edges part or are
//!   smooth, however many there are, and for flat openings.
//! - Where outer and inward edges meet in a corner, and for other curves, the sharp skin is made first, and `fillet` rolls
//!   a ball with the same radius along its edges.

use super::corner::Corner;
use super::edge::{Meeting, smooth};
use super::face::{Face, faces, name};
use super::{Moved, SAME, SMOOTH, base, missing, moved, owners, shells, told};
use crate::{Radius, Rounding, fillet};
use body::exact::{self, Loop, Side};
use body::measure::Tree;
use body::{Body, Mesh, Shapes, Topology, topology};
use geom::{Curve, Frame, Segment, Surface, angle_near};
use num::{Error, Fault, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// The solid whose faces have moved by the distances in `out`, as `moved` makes it, but round where they part. At the
/// faces in `open` nothing is round: there the skin ends.
pub(crate) fn rounded(shapes: &mut Shapes, body: &Body, old: &Topology, out: &[f64], open: &[bool]) -> Result<Moved> {
    if out.iter().all(|out| *out == 0.0) {
        return Ok(Moved::not(body, old));
    }
    let kinds = {
        let splines = base::splines(shapes, body, old, out)?;
        let faces = faces(shapes, body, old, out, &splines)?;
        kinds(old, &faces, &smooth(old, &faces)?, open)?
    };
    if !kinds.contains(&Kind::Parts) {
        return moved(shapes, body, old, out);
    }
    if kinds.iter().all(|kind| *kind != Kind::Closes)
        && let Some(done) = whole(shapes, body, old, out, open, &kinds)?
    {
        return Ok(done);
    }
    rolled(shapes, body, old, out, open)
}

/// What an edge becomes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Its faces go on into each other, also on the skin.
    Smooth,
    /// They part, and the skin goes round it.
    Parts,
    /// They come closer and cross.
    Closes,
    /// One of them is open.
    Ends,
}

fn kinds(topology: &Topology, faces: &[Face], smooth: &[bool], open: &[bool]) -> Result<Vec<Kind>> {
    let mut result = Vec::with_capacity(topology.edges.len());
    for (number, edge) in topology.edges.iter().enumerate() {
        let [one, two] = edge.faces[..] else {
            return Err(Error::refused("a surface body has no round skin"));
        };
        let [a, b] = [one, two].map(|face| &faces[face as usize]);
        if [one, two].into_iter().any(|face| open[face as usize]) {
            result.push(Kind::Ends);
            continue;
        }
        if smooth[number] {
            result.push(Kind::Smooth);
            continue;
        }
        let kind = turn(topology, faces, number)?;
        let parts = |out: f64| out != 0.0 && (out > 0.0) == (kind > 0);
        if (parts(a.out) || parts(b.out)) && (a.out - b.out).abs() > SAME {
            return Err(missing(&format!(
                "a round edge between walls of different thickness, {} and {}",
                a.name, b.name
            )));
        }
        result.push(if parts(a.out) { Kind::Parts } else { Kind::Closes });
    }
    Ok(result)
}

/// 1 at an outer edge of the solid, -1 at an inward one.
fn turn(topology: &Topology, faces: &[Face], number: usize) -> Result<i32> {
    let edge = &topology.edges[number];
    let [left, right] = sides(topology, number as u32)?;
    let mut sign = 0;
    for i in 0..=8 {
        let t = edge.curve.start + (edge.curve.end - edge.curve.start) * f64::from(i) / 8.0;
        let [place, way, _] = edge.curve.curve.derivatives(t);
        let normal = |face: usize| faces[face].look(place, 0.0, None).map(|look| look.normal);
        let (Some(m), Some(n)) = (normal(left), normal(right)) else {
            return Err(Error::broken("a face without a direction at its edge"));
        };
        let way = if edge.curve.end < edge.curve.start { -way } else { way };
        // From the edge into the left face it goes along m x way
        let now = if n.dot(m.cross(way)) < 0.0 { 1 } else { -1 };
        if sign != 0 && sign != now {
            let (a, b) = (&faces[left].name, &faces[right].name);
            return Err(missing(&format!(
                "a round skin at an edge that turns from outside to inside, between {a} and {b}"
            )));
        }
        sign = now;
    }
    Ok(sign)
}

/// The faces on the left and on the right of an edge, seen from outside.
fn sides(topology: &Topology, edge: u32) -> Result<[usize; 2]> {
    let mut result = [None; 2];
    for (number, face) in topology.faces.iter().enumerate() {
        for (_, back) in face.loops.iter().flat_map(|border| &border.edges).filter(|side| side.0 == edge) {
            result[usize::from(*back)] = Some(number);
        }
    }
    let [Some(left), Some(right)] = result else { return Err(Error::broken("an edge without two sides")) };
    Ok([left, right])
}

/// The skin as one piece; none when `skin` cannot make it.
fn whole(
    shapes: &mut Shapes,
    body: &Body,
    old: &Topology,
    out: &[f64],
    open: &[bool],
    kinds: &[Kind],
) -> Result<Option<Moved>> {
    let made = {
        let splines = base::splines(shapes, body, old, out)?;
        let faces = faces(shapes, body, old, out, &splines)?;
        if faces.iter().any(Face::vanishes) {
            return Ok(None);
        }
        match (Skin { topology: old, faces: &faces, open, kinds }).build() {
            Ok(made) => made,
            // The other way may know a better word
            Err(error) if error.fault == Fault::Missing => return Ok(None),
            Err(error) => return Err(error),
        }
    };
    let Some((exact, beside)) = made else { return Ok(None) };
    let all: Vec<usize> = (0..old.faces.len()).chain(beside.iter().copied()).collect();
    let made = body::faces::body(shapes, &exact).map_err(|error| told(error, shapes, old, &all, out))?;
    let mut surfaces = Vec::with_capacity(old.faces.len());
    let mut round = BTreeMap::new();
    for (number, face) in exact.faces.into_iter().enumerate() {
        let surface = shapes.number(face.surface);
        match beside.get(number.wrapping_sub(old.faces.len())) {
            Some(owner) => _ = round.insert(surface, *owner as u32),
            None => surfaces.push(Some(surface)),
        }
    }
    let faces = owners(body, old, out, &made, &surfaces, &round)?;
    Ok(Some(Moved { body: made, faces }))
}

/// The sharp skin, along whose edges a ball has rolled.
fn rolled(shapes: &mut Shapes, body: &Body, old: &Topology, out: &[f64], open: &[bool]) -> Result<Moved> {
    let sharp = moved(shapes, body, old, out)?;
    let own = topology(shapes, &sharp.body)?;
    let owner = |face: u32| sharp.faces[own.faces[face as usize].triangles[0] as usize] as usize;
    let none = vec![0.0; own.faces.len()];
    let mut chosen: BTreeMap<u64, Vec<u32>> = BTreeMap::new();
    let mut beside = vec![false; own.faces.len()];
    {
        let splines = base::splines(shapes, &sharp.body, &own, &none)?;
        let faces = faces(shapes, &sharp.body, &own, &none, &splines)?;
        let smooth = smooth(&own, &faces)?;
        for (number, edge) in own.edges.iter().enumerate() {
            let [a, b] = edge.faces[..] else { continue };
            let [far, other] = [a, b].map(|face| out[owner(face)]);
            if smooth[number] || [a, b].into_iter().any(|face| open[owner(face)]) || far == 0.0 && other == 0.0 {
                continue;
            }
            let kind = turn(&own, &faces, number)?;
            if (far > 0.0) != (kind > 0) && (other > 0.0) != (kind > 0) {
                continue;
            }
            if (far - other).abs() > SAME {
                let [a, b] = [a, b].map(|face| name(shapes, old, owner(face)));
                return Err(missing(&format!("a round edge between walls of different thickness, {a} and {b}")));
            }
            chosen.entry(far.abs().to_bits()).or_default().push(number as u32);
            [a, b].into_iter().for_each(|face| beside[face as usize] = true);
        }
    }
    if chosen.is_empty() {
        return Ok(sharp);
    }
    let step = |(radius, edges)| Rounding { edges, radius: Radius::Constant(f64::from_bits(radius)), smooth: false };
    let roundings: Vec<Rounding> = chosen.into_iter().map(step).collect();
    let made = fillet(shapes, &sharp.body, &own, &roundings, true).map_err(|error| match error.fault {
        Fault::Missing | Fault::Refused => missing(&format!("a round skin here: {}", error.text)),
        _ => error,
    })?;
    // What lies on the sharp skin keeps its face, and what is round belongs to the nearest one of those at round edges
    let whole = Tree::new(&sharp.body.mesh)?;
    let mesh = &sharp.body.mesh;
    let picked: Vec<u32> =
        own.faces.iter().zip(&beside).filter(|(_, beside)| **beside).flat_map(|(f, _)| f.triangles.clone()).collect();
    let part = |of: fn(&Mesh, usize) -> u32| picked.iter().map(|t| of(mesh, *t as usize)).collect::<Vec<u32>>();
    let round = Tree::new(&Mesh {
        points: mesh.points.clone(),
        triangles: picked.iter().map(|t| mesh.triangles[*t as usize]).collect(),
        surfaces: part(|mesh, t| mesh.surfaces[t]),
    })?;
    let mut result = Vec::with_capacity(made.mesh.triangles.len());
    for (corners, surface) in made.mesh.triangles.iter().zip(&made.mesh.surfaces) {
        let [a, b, c] = corners.map(|corner| made.mesh.points[corner as usize]);
        let middle = (a + b + c) / 3.0;
        let there = whole.nearest(middle).triangle as usize;
        let triangle = if mesh.surfaces[there] == *surface {
            there
        } else {
            picked[round.nearest(middle).triangle as usize] as usize
        };
        result.push(sharp.faces[triangle]);
    }
    Ok(Moved { body: made, faces: result })
}

/// Everything about the solid that the skin is built from.
struct Skin<'a> {
    topology: &'a Topology,
    faces: &'a [Face<'a>],
    open: &'a [bool],
    kinds: &'a [Kind],
}

/// The parts of a skin in the making.
#[derive(Default)]
struct Parts {
    body: exact::Body,
    /// For each corner of the solid and each face there the new corner.
    corners: BTreeMap<(u32, usize), u32>,
    /// Around the ends of the round edges: for an edge and whether it is its end, the arc and whether it goes from the
    /// right face to the left one.
    arcs: BTreeMap<(usize, bool), (u32, bool)>,
    /// For each new face one of those beside it.
    beside: Vec<usize>,
}

impl Skin<'_> {
    /// The exact body, and for each face behind those of the solid the number of one beside it. None for what this way
    /// is not made for.
    fn build(&self) -> Result<Option<(exact::Body, Vec<usize>)>> {
        let topology = self.topology;
        let whole = |edge: &body::Edge| edge.corners.is_none_or(|[a, b]| a != b);
        let known = |(edge, kind): (&body::Edge, &Kind)| {
            *kind != Kind::Parts || matches!(edge.curve.curve, Curve::Line { .. } | Curve::Circle { .. })
        };
        if !topology.edges.iter().all(whole) || !topology.edges.iter().zip(self.kinds).all(known) {
            return Ok(None);
        }
        // An edge as its faces share it, and as each of the two has it for itself: first the left one
        let mut shared = Vec::with_capacity(topology.edges.len());
        let mut own = Vec::with_capacity(topology.edges.len());
        for (number, edge) in topology.edges.iter().enumerate() {
            shared.push(Meeting::new(edge, self.faces, self.kinds[number] == Kind::Smooth)?);
            let pair = sides(topology, number as u32)?;
            own.push((pair, pair.map(|face| Meeting::of(edge, &self.faces[face]))));
        }
        let mut parts = Parts::default();
        for corner in 0..topology.corners.len() as u32 {
            if !self.corner(&mut parts, corner, &shared, &own)? {
                return Ok(None);
            }
        }
        // For each old edge the new ones of its left and its right face
        let mut edges = Vec::with_capacity(topology.edges.len());
        for (number, edge) in topology.edges.iter().enumerate() {
            let (pair, own) = &own[number];
            let mut make = |meeting: &Meeting, face: usize| -> Result<Option<u32>> {
                let ends = match edge.corners {
                    Some(ends) => {
                        let [a, b] = ends.map(|end| parts.corners.get(&(end, face)).copied());
                        let (Some(a), Some(b)) = (a, b) else { return Ok(None) };
                        [a, b]
                    }
                    None => {
                        parts.body.corners.push(meeting.place(edge.curve.start)?);
                        [parts.body.corners.len() as u32 - 1; 2]
                    }
                };
                let places = ends.map(|end| parts.body.corners[end as usize]);
                let curve = meeting.curve(places, edge.corners.is_none())?;
                parts.body.edges.push(exact::Edge { curve, start: ends[0], end: ends[1] });
                Ok(Some(parts.body.edges.len() as u32 - 1))
            };
            let both = if self.kinds[number] == Kind::Parts {
                [make(&own[0], pair[0])?, make(&own[1], pair[1])?]
            } else {
                // The corners of an open face lie apart; those of the other one count
                let face = if self.open[pair[0]] { pair[1] } else { pair[0] };
                [make(&shared[number], face)?; 2]
            };
            let [Some(left), Some(right)] = both else { return Ok(None) };
            edges.push([left, right]);
        }
        for (number, old) in topology.faces.iter().enumerate() {
            let Ok(surface) = &self.faces[number].moved else { return Ok(None) };
            let mut loops = Vec::with_capacity(old.loops.len());
            for border in &old.loops {
                let own = |(edge, back): &(u32, bool)| Side {
                    edge: edges[*edge as usize][usize::from(*back)],
                    forward: !back,
                };
                let Some(all) = parts.bridged(&border.edges.iter().map(own).collect::<Vec<_>>()) else {
                    return Ok(None);
                };
                loops.push(Loop::Edges(all));
            }
            parts.body.faces.push(new_face(surface.clone(), old.reversed, loops));
        }
        for (number, edge) in topology.edges.iter().enumerate().filter(|(i, _)| self.kinds[*i] == Kind::Parts) {
            let ([left, right], pair) = (edges[number], own[number].0);
            let loops = if edge.corners.is_none() {
                vec![
                    Loop::Edges(vec![Side { edge: right, forward: true }]),
                    Loop::Edges(vec![Side { edge: left, forward: false }]),
                ]
            } else {
                let (Some(&(last, last_way)), Some(&(first, first_way))) =
                    (parts.arcs.get(&(number, true)), parts.arcs.get(&(number, false)))
                else {
                    return Ok(None);
                };
                vec![Loop::Edges(vec![
                    Side { edge: right, forward: true },
                    Side { edge: last, forward: last_way },
                    Side { edge: left, forward: false },
                    Side { edge: first, forward: !first_way },
                ])]
            };
            let far = self.faces[pair[0]].out;
            let Some(surface) = self.tube(edge, pair, far.abs()) else { return Ok(None) };
            parts.body.faces.push(new_face(surface, far < 0.0, loops));
            parts.beside.push(pair[0]);
        }
        self.balls(&mut parts)?;
        parts.body.solid = true;
        parts.body.shells = shells(&parts.body);
        Ok(Some((parts.body, parts.beside)))
    }

    fn normal(&self, face: usize, place: Vec3) -> Result<Vec3> {
        let look = self.faces[face].look(place, 0.0, None);
        Ok(look.ok_or_else(|| missing(&format!("a round skin at the tip of {}", self.faces[face].name)))?.normal)
    }

    /// The edges at a corner, each with whether it ends there.
    fn around(&self, corner: u32) -> Vec<(usize, bool)> {
        let ends = |(number, edge): (usize, &body::Edge)| {
            edge.corners.and_then(|ends| ends.iter().position(|end| *end == corner)).map(|end| (number, end == 1))
        };
        self.topology.edges.iter().enumerate().filter_map(ends).collect()
    }

    /// The new corners at one of the solid, and the arcs between them. False for what this way is not made for.
    fn corner(
        &self,
        parts: &mut Parts,
        corner: u32,
        shared: &[Meeting],
        own: &[([usize; 2], [Meeting; 2])],
    ) -> Result<bool> {
        let place = self.topology.corners[corner as usize];
        let around = self.around(corner);
        let faces: Vec<usize> = around.iter().flat_map(|(edge, _)| own[*edge].0).collect();
        let round: Vec<(usize, bool)> =
            around.iter().copied().filter(|(edge, _)| self.kinds[*edge] == Kind::Parts).collect();
        let is = |face: usize| self.open[face];
        if faces.iter().any(|face| is(*face)) {
            let mut openings: Vec<usize> = faces.iter().copied().filter(|face| is(*face)).collect();
            openings.dedup();
            openings.sort_unstable();
            openings.dedup();
            if round.is_empty() {
                // No more than the edge of an opening, perhaps with a smooth edge that comes there
                let moved = Corner::new(corner, place, self.topology, shared).moved(self.faces, shared)?;
                parts.add(corner, &faces, moved);
                return Ok(true);
            }
            let ([opening], [(edge, end)], 3) = (&openings[..], &round[..], around.len()) else { return Ok(false) };
            if !matches!(self.faces[*opening].surface(), Surface::Plane { .. }) {
                return Ok(false);
            }
            // The round edge runs up to the plane of the opening
            let (pair, meetings) = &own[*edge];
            let mut places = [Vec3::ZERO; 2];
            for side in 0..2 {
                let meeting = std::slice::from_ref(&meetings[side]);
                let along = Corner::new(corner, place, self.topology, shared);
                places[side] = along.along((0, *end), &self.faces[*opening], meeting)?;
                parts.add(corner, &[pair[side]], places[side]);
            }
            let Some(curve) = self.cut(*edge, *end, *opening, [places[1], places[0]])? else { return Ok(false) };
            let [from, to] = [pair[1], pair[0]].map(|face| parts.corners[&(corner, face)]);
            parts.body.edges.push(exact::Edge { curve, start: from, end: to });
            parts.arcs.insert((*edge, *end), (parts.body.edges.len() as u32 - 1, true));
            return Ok(true);
        }
        if round.len() < 2 && !round.is_empty() {
            return Ok(false);
        }
        // Smooth neighbours share a normal, and with it their place
        for face in &faces {
            if parts.corners.contains_key(&(corner, *face)) {
                continue;
            }
            let moved = place + self.normal(*face, place)? * self.faces[*face].out;
            let near = |known: &&usize| {
                parts
                    .corners
                    .get(&(corner, **known))
                    .is_some_and(|number| (parts.body.corners[*number as usize] - moved).length() < SAME)
            };
            match faces.iter().find(near).map(|known| parts.corners[&(corner, *known)]) {
                Some(number) => _ = parts.corners.insert((corner, *face), number),
                None => parts.add(corner, &[*face], moved),
            }
        }
        for (edge, end) in round {
            let [left, right] = own[edge].0;
            let [from, to] = [right, left].map(|face| parts.corners[&(corner, face)]);
            // Two round edges that go on into each other share the arc between them
            let known = parts.arcs.iter().find_map(|(at, (arc, way))| {
                let made = &parts.body.edges[*arc as usize];
                let same = self.topology.edges[at.0].corners.is_some_and(|ends| ends[usize::from(at.1)] == corner);
                let way = if *way { [made.start, made.end] } else { [made.end, made.start] };
                (same && (way == [from, to] || way == [to, from])).then_some((*arc, made.start == from))
            });
            let arc = match known {
                Some(known) => known,
                None => {
                    let [a, b] = [from, to].map(|end| parts.body.corners[end as usize]);
                    let Some(curve) = arc(place, a, b) else { return Ok(false) };
                    parts.body.edges.push(exact::Edge { curve, start: from, end: to });
                    (parts.body.edges.len() as u32 - 1, true)
                }
            };
            parts.arcs.insert((edge, end), arc);
        }
        Ok(true)
    }

    /// The curve in which the skin around an edge ends in the plane of an opening.
    fn cut(&self, edge: usize, end: bool, opening: usize, [from, to]: [Vec3; 2]) -> Result<Option<Segment>> {
        let old = &self.topology.edges[edge].curve;
        let [_, way, _] = old.curve.derivatives(if end { old.end } else { old.start });
        let Surface::Plane { frame } = &self.faces[opening].moved.clone()? else { return Ok(None) };
        let (Some(way), normal) = (way.unit(), frame.z) else { return Ok(None) };
        let square = way.cross(normal).length();
        let far = self.faces[sides(self.topology, edge as u32)?[0]].out.abs();
        let place =
            self.topology.corners[self.topology.edges[edge].corners.map_or(0, |ends| ends[usize::from(end)]) as usize];
        if square < 1e-12 {
            return Ok(arc(place, from, to));
        }
        let Curve::Line { .. } = old.curve else { return Ok(None) };
        // Along the way it is as long as the edge lies aslant, across it no longer than the radius
        let lean = way.dot(normal).abs();
        let long = (way - normal * way.dot(normal)).unit();
        let Some(frame) = long.filter(|_| lean > SMOOTH).and_then(|long| Frame::new(place, normal, long)) else {
            return Ok(None);
        };
        let curve = Curve::Ellipse { frame, major: far / lean, minor: far };
        let angle = |place: Vec3| {
            let local = frame.local(place);
            (local.y / far).atan2(local.x * lean / far)
        };
        let start = angle(from);
        // The skin goes less than half around its edge
        Ok(Some(Segment { curve, start, end: angle_near(angle(to), start) }))
    }

    /// The surface around an edge.
    fn tube(&self, edge: &body::Edge, [a, b]: [usize; 2], far: f64) -> Option<Surface> {
        let middle = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
        match &edge.curve.curve {
            Curve::Line { origin, direction } => {
                // Its seam lies on the far side
                let sum =
                    self.normal(a, middle).ok()? * self.faces[a].out + self.normal(b, middle).ok()? * self.faces[b].out;
                Some(Surface::Cylinder { frame: Frame::new(*origin, *direction, -sum)?, radius: far })
            }
            Curve::Circle { frame, radius } => Some(Surface::Torus { frame: *frame, major: *radius, minor: far }),
            _ => None,
        }
    }

    /// The pieces of balls at the corners between three and more arcs.
    fn balls(&self, parts: &mut Parts) -> Result<()> {
        for (number, place) in (0u32..).zip(&self.topology.corners) {
            let round: Vec<(usize, bool)> =
                self.around(number).into_iter().filter(|(edge, _)| self.kinds[*edge] == Kind::Parts).collect();
            if round.len() < 3 {
                continue;
            }
            // The ball walks each arc against the way of the round face beside it
            let side = |(edge, end): &(usize, bool)| {
                let (arc, way) = parts.arcs[&(*edge, *end)];
                Side { edge: arc, forward: way != *end }
            };
            let mut open: Vec<Side> = round.iter().map(side).collect();
            let ends = |side: &Side| {
                let edge = &parts.body.edges[side.edge as usize];
                if side.forward { [edge.start, edge.end] } else { [edge.end, edge.start] }
            };
            let mut all = vec![open.remove(0)];
            while let Some(next) = open.iter().position(|side| ends(side)[0] == ends(&all[all.len() - 1])[1]) {
                all.push(open.remove(next));
            }
            if !open.is_empty() || ends(&all[all.len() - 1])[1] != ends(&all[0])[0] {
                return Err(missing(&format!("a round skin at the corner {}", super::at(*place))));
            }
            let sum =
                all.iter().fold(Vec3::ZERO, |sum, side| sum + parts.body.corners[ends(side)[0] as usize] - *place);
            let beside = sides(self.topology, round[0].0 as u32)?[0];
            let out = self.faces[beside].out;
            // The seam and the poles lie on the far side and across
            let x = (-sum).unit().unwrap_or(Vec3::X);
            let across = if x.z.abs() < 0.9 { x.cross(Vec3::Z) } else { x.cross(Vec3::X) };
            let frame = Frame::new(*place, across, x).ok_or_else(|| Error::broken("a ball without a frame"))?;
            let surface = Surface::Sphere { frame, radius: out.abs() };
            parts.body.faces.push(new_face(surface, out < 0.0, vec![Loop::Edges(all)]));
            parts.beside.push(beside);
        }
        Ok(())
    }
}

impl Parts {
    /// A new corner that some faces share.
    fn add(&mut self, corner: u32, faces: &[usize], place: Vec3) {
        self.body.corners.push(place);
        let number = self.body.corners.len() as u32 - 1;
        for face in faces {
            self.corners.insert((corner, *face), number);
        }
    }

    /// The border of a face, with the arcs put in where one side does not begin where the last one has ended: there a
    /// round edge ends in an opening.
    fn bridged(&self, sides: &[Side]) -> Option<Vec<Side>> {
        let ends = |side: &Side| {
            let edge = &self.body.edges[side.edge as usize];
            if side.forward { [edge.start, edge.end] } else { [edge.end, edge.start] }
        };
        let mut result = Vec::with_capacity(sides.len());
        for (i, side) in sides.iter().enumerate() {
            result.push(*side);
            let way = [ends(side)[1], ends(&sides[(i + 1) % sides.len()])[0]];
            if way[0] == way[1] {
                continue;
            }
            result.push(self.arcs.values().find_map(|(arc, _)| {
                [true, false].map(|forward| Side { edge: *arc, forward }).into_iter().find(|side| ends(side) == way)
            })?);
        }
        Some(result)
    }
}

fn new_face(surface: Surface, flipped: bool, loops: Vec<Loop>) -> exact::Face {
    exact::Face { name: String::new(), color: None, surface, flipped, loops }
}

/// The shorter arc around a centre from one place to another one that is as far from it.
fn arc(centre: Vec3, from: Vec3, to: Vec3) -> Option<Segment> {
    let [a, b] = [from - centre, to - centre];
    let frame = Frame::new(centre, a.cross(b), a)?;
    let end = a.cross(b).length().atan2(a.dot(b));
    (end > 0.0 && end < PI).then_some(Segment { curve: Curve::Circle { frame, radius: a.length() }, start: 0.0, end })
}
