// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Two solids that meet in planes become one by their exact faces and edges, not by their facets.
//!
//! One is what lies outside of a block, the other what lies inside. Along the sides of the block both have the same edges,
//! except where the inner one was rounded and the outer one was not: there a piece of the side stays as a flat face. A join
//! of the meshes would give round faces new facets, and where such a face goes on into a rounding, their border moves
//! along the face by a multiple of what the facets lie beside it.

use super::missing;
use crate::faces::gap::finish;
use crate::faces::parts::{Part, Parts, Side, middle};
use body::{Body, Shapes, Topology, topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// Corners of both solids that are the same come from their facets and lie so near to each other, in millimetres.
const NEAR: f64 = 0.005;
/// So many steps find where an edge goes through a side.
const STEPS: usize = 60;

/// Both solids in one set of parts.
struct Both {
    parts: Parts,
    /// The surface of each face in the table.
    surfaces: Vec<u32>,
    /// For each edge whether it belongs to the outer solid.
    outer: Vec<bool>,
    /// For edges along splines the whole line of which they are a piece.
    whole: BTreeMap<usize, Segment>,
}

/// The solid of both. `inside` is a part of `round`, whose edges tell where borders go that `inside` has a piece of.
/// `sides` are the surfaces of the block; only on `flats` a piece may stay.
pub(super) fn stitched(
    shapes: &mut Shapes,
    outside: &Body,
    [inside, round]: [&Body; 2],
    sides: &[u32],
    flats: &[u32],
) -> Result<Body> {
    let all: BTreeSet<u32> = sides.iter().chain(flats).copied().collect();
    let mut both = Both::new(shapes, outside, inside, round)?;
    both.divide(&all);
    let same = both.weld(shapes, &all)?;
    both.merge(shapes, &all, flats)?;
    let parts = &mut both.parts;
    let used = |edge: &usize| {
        parts.faces.iter().flatten().any(|face| face.loops.iter().flatten().any(|side| side.edge == *edge))
    };
    let touched: BTreeSet<usize> = (0..parts.edges.len())
        .filter(|edge| same.contains(&parts.edges[*edge].start) || same.contains(&parts.edges[*edge].end))
        .filter(used)
        .collect();
    finish(parts, &touched, false)?;
    parts.body(shapes)
}

impl Both {
    fn new(shapes: &Shapes, outside: &Body, inside: &Body, round: &Body) -> Result<Both> {
        let [outer, inner] = [topology(shapes, outside)?, topology(shapes, inside)?];
        let mut parts = Parts::new(shapes, outside, &outer)?;
        let more = Parts::new(shapes, inside, &inner)?;
        let (corner, first, face) = (parts.corners.len(), parts.edges.len(), parts.faces.len());
        parts.corners.extend(more.corners);
        parts.edges.extend(more.edges.into_iter().map(|mut edge| {
            edge.start += corner;
            edge.end += corner;
            edge
        }));
        parts.faces.extend(more.faces.into_iter().map(|own| {
            own.map(|mut own| {
                own.loops.iter_mut().flatten().for_each(|side| side.edge += first);
                own
            })
        }));
        parts.skins.extend(
            more.skins.into_iter().map(|(faces, solid)| (faces.into_iter().map(|own| own + face).collect(), solid)),
        );
        parts.volume += more.volume;
        parts.changed = (0..parts.faces.len()).collect();
        let surfaces = outer.faces.iter().chain(&inner.faces).map(|face| face.surface).collect();
        let outer = (0..parts.edges.len()).map(|edge| edge < first).collect();
        let mut both = Both { parts, surfaces, outer, whole: BTreeMap::new() };
        both.whole = both.lines(&topology(shapes, round)?);
        Ok(both)
    }

    /// The edges of the round body on which edges of the inner solid lie that are splines.
    fn lines(&self, round: &Topology) -> BTreeMap<usize, Segment> {
        let mut found = BTreeMap::new();
        for (edge, own) in self.beside().into_iter().filter(|(edge, _)| !self.outer[*edge]) {
            let Some(curve) = self.parts.edges[edge].curve.as_ref() else { continue };
            if !matches!(curve.curve, Curve::Spline(_)) {
                continue;
            }
            let places = [curve.start_point(), middle(curve), curve.end_point()];
            let holds =
                |line: &Segment| places.iter().all(|p| (line.curve.point(line.nearest(*p)) - *p).length() <= NEAR);
            let line = round.edges.iter().find(|line| {
                let &[a, b] = &line.faces[..] else { return false };
                let [a, b] = [a, b].map(|face| round.faces[face as usize].surface);
                [a.min(b), a.max(b)] == own && holds(&line.curve)
            });
            if let Some(line) = line {
                found.insert(edge, line.curve.clone());
            }
        }
        found
    }

    /// The two surfaces beside each edge, the smaller number first. An edge that no face names has none.
    fn beside(&self) -> BTreeMap<usize, [u32; 2]> {
        let mut found: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
        for (number, face) in self.parts.faces.iter().enumerate() {
            for side in face.iter().flat_map(|face| face.loops.iter().flatten()) {
                found.entry(side.edge).or_default().push(self.surfaces[number]);
            }
        }
        let pair = |(edge, own): (usize, Vec<u32>)| match own[..] {
            [a, b] => Some((edge, [a.min(b), a.max(b)])),
            _ => None,
        };
        found.into_iter().filter_map(pair).collect()
    }

    /// Divides the edges in the sides where an edge of the other solid on the same two faces begins or ends.
    fn divide(&mut self, sides: &BTreeSet<u32>) {
        let beside: Vec<(usize, [u32; 2])> =
            self.beside().into_iter().filter(|(_, pair)| pair.iter().any(|own| sides.contains(own))).collect();
        let ends = |edge: &usize| {
            let edge = &self.parts.edges[*edge];
            [edge.start, edge.end].map(|end| self.parts.corners[end])
        };
        // As they are before the first one is divided
        let ends: BTreeMap<usize, [Vec3; 2]> = beside.iter().map(|(edge, _)| (*edge, ends(edge))).collect();
        for (edge, pair) in &beside {
            let Some(curve) = self.parts.edges[*edge].curve.clone() else { continue };
            if self.parts.edges[*edge].start == self.parts.edges[*edge].end {
                continue;
            }
            let others = beside.iter().filter(|(other, own)| own == pair && self.outer[*other] != self.outer[*edge]);
            let mut at: Vec<f64> = Vec::new();
            for (other, _) in others {
                for p in ends[other] {
                    let t = curve.nearest(p);
                    let place = curve.curve.point(t);
                    let ends = [curve.start_point(), curve.end_point()];
                    let is_new = at.iter().all(|known| (curve.curve.point(*known) - place).length() > NEAR);
                    if (place - p).length() <= NEAR && ends.iter().all(|end| (*end - place).length() > NEAR) && is_new {
                        at.push(t);
                    }
                }
            }
            if at.is_empty() {
                continue;
            }
            at.sort_by(|a, b| a.total_cmp(b));
            if curve.end < curve.start {
                at.reverse();
            }
            let stops: Vec<f64> = [curve.start].into_iter().chain(at).chain([curve.end]).collect();
            let piece = |ends: &[f64]| Segment { curve: curve.curve.clone(), start: ends[0], end: ends[1] };
            self.cut(*edge, stops.windows(2).map(piece).collect());
        }
    }

    /// Makes several edges out of one, one after the other.
    fn cut(&mut self, edge: usize, pieces: Vec<Segment>) {
        let end = self.parts.edges[edge].end;
        let last = pieces.len() - 1;
        let (mut from, mut own) = (self.parts.edges[edge].start, vec![edge]);
        for (i, piece) in pieces.into_iter().enumerate() {
            let to = if i == last { end } else { self.parts.corner(piece.end_point()) };
            let near = middle(&piece);
            let number = if i == 0 { edge } else { self.parts.edge(from, to, near) };
            if i > 0 {
                self.outer.push(self.outer[edge]);
            }
            let new = &mut self.parts.edges[number];
            (new.start, new.end, new.near, new.curve) = (from, to, near, Some(piece));
            if i > 0 {
                own.push(number);
            }
            from = to;
        }
        for border in self.parts.faces.iter_mut().flatten().flat_map(|face| &mut face.loops) {
            let all = |side: &Side| -> Vec<Side> {
                if side.edge != edge {
                    return vec![*side];
                }
                let forward = side.forward;
                let one = own.iter().map(|edge| Side { edge: *edge, forward });
                if forward { one.collect() } else { one.rev().collect() }
            };
            *border = border.iter().flat_map(all).collect();
        }
    }

    /// Makes one corner of those that both solids have, exactly where an edge goes through the side. Gives their numbers.
    fn weld(&mut self, shapes: &Shapes, sides: &BTreeSet<u32>) -> Result<BTreeSet<usize>> {
        let beside = self.beside();
        let in_side = |edge: &usize| beside.get(edge).is_some_and(|pair| pair.iter().any(|own| sides.contains(own)));
        // The sides in which each corner lies
        let mut lies: BTreeMap<usize, BTreeSet<u32>> = BTreeMap::new();
        for (edge, pair) in &beside {
            for corner in [self.parts.edges[*edge].start, self.parts.edges[*edge].end] {
                lies.entry(corner).or_default().extend(pair.iter().copied().filter(|own| sides.contains(own)));
            }
        }
        lies.retain(|_, own| !own.is_empty());
        let mut first: Vec<usize> = (0..self.parts.corners.len()).collect();
        let known: Vec<usize> = lies.keys().copied().collect();
        for (i, a) in known.iter().enumerate() {
            for b in &known[i + 1..] {
                let gap = (self.parts.corners[*a] - self.parts.corners[*b]).length();
                if gap <= NEAR && first[*b] == *b && lies[a] == lies[b] {
                    first[*b] = first[*a];
                }
            }
        }
        let owners = self.parts.owners();
        let mut result = BTreeSet::new();
        for (corner, own) in &lies {
            result.insert(first[*corner]);
            // An edge that comes out of the side says exactly where. Between faces that go on into each other it is the
            // only one that knows: where two such faces touch cannot be found by crossing them
            let through = (0..self.parts.edges.len())
                .filter(|edge| {
                    let ends = [self.parts.edges[*edge].start, self.parts.edges[*edge].end];
                    beside.contains_key(edge) && !in_side(edge) && ends.iter().any(|end| first[*end] == first[*corner])
                })
                .max_by_key(|edge| {
                    let faces = [true, false].map(|forward| owners.get(&Side { edge: *edge, forward }));
                    let is_smooth = match faces {
                        [Some(one), Some(two)] => self.parts.smooth(*edge, [one.0, two.0]),
                        _ => false,
                    };
                    (is_smooth, *edge)
                });
            let (Some(edge), Some(side)) = (through, own.first()) else { continue };
            let Some(Surface::Plane { frame }) = shapes.surfaces.get(*side as usize) else {
                return Err(Error::broken("a side that is not flat"));
            };
            if let Some(curve) = self.whole.get(&edge).or(self.parts.edges[edge].curve.as_ref()) {
                self.parts.corners[first[*corner]] = pass(curve, frame, self.parts.corners[*corner]);
            }
        }
        for edge in &mut self.parts.edges {
            (edge.start, edge.end) = (first[edge.start], first[edge.end]);
        }
        // The pieces of whole lines go right up to their corners
        for (edge, line) in &self.whole {
            let own = &mut self.parts.edges[*edge];
            let Some(old) = own.curve.as_ref() else { continue };
            let [start, end] = [own.start, own.end].map(|corner| line.nearest(self.parts.corners[corner]));
            let new = Segment { curve: line.curve.clone(), start, end };
            // Not where the piece goes over the ends of the line
            if own.start != own.end && (middle(&new) - old.curve.point(old.nearest(middle(&new)))).length() <= NEAR {
                own.curve = Some(new);
            }
        }
        Ok(result)
    }

    /// Takes the edges away that both have in the sides, makes one face of those that go on into each other, and leaves
    /// of the sides what only one of both covers.
    fn merge(&mut self, shapes: &Shapes, sides: &BTreeSet<u32>, flats: &[u32]) -> Result<()> {
        let beside = self.beside();
        let in_side: Vec<usize> = beside
            .iter()
            .filter(|(_, pair)| pair.iter().any(|own| sides.contains(own)))
            .map(|(edge, _)| *edge)
            .collect();
        let mut gone: BTreeSet<usize> = BTreeSet::new();
        let mut root: Vec<usize> = (0..self.parts.faces.len()).collect();
        let owners = self.parts.owners();
        let walls = |edge: usize| -> Vec<usize> {
            let faces = [true, false].map(|forward| owners.get(&Side { edge, forward }).map(|owner| owner.0));
            faces.into_iter().flatten().filter(|face| !sides.contains(&self.surfaces[*face])).collect()
        };
        for one in in_side.iter().filter(|edge| self.outer[**edge]) {
            let twin = in_side.iter().copied().find(|two| {
                !gone.contains(two) && !self.outer[*two] && beside[two] == beside[one] && self.is_same(*one, *two)
            });
            let Some(two) = twin else { continue };
            gone.extend([*one, two]);
            if let ([a, ..], [b, ..]) = (&walls(*one)[..], &walls(two)[..]) {
                let (a, b) = (root[*a].min(root[*b]), root[*a].max(root[*b]));
                root.iter_mut().filter(|own| **own == b).for_each(|own| *own = a);
            }
        }
        let mut left: BTreeMap<u32, Vec<Side>> = BTreeMap::new();
        for number in 0..self.parts.faces.len() {
            let Some(mut face) = self.parts.faces[number].take() else { continue };
            for border in &mut face.loops {
                border.retain(|side| !gone.contains(&side.edge));
            }
            face.loops.retain(|border| !border.is_empty());
            let surface = self.surfaces[number];
            if sides.contains(&surface) {
                left.entry(surface).or_default().extend(face.loops.iter().flatten());
            } else if let Some(Some(first)) = self.parts.faces.get_mut(root[number]).filter(|_| root[number] != number)
            {
                first.loops.append(&mut face.loops);
            } else {
                self.parts.faces[number] = Some(face);
            }
        }
        for (surface, border) in left.into_iter().filter(|(_, border)| !border.is_empty()) {
            if !flats.contains(&surface) {
                return Err(missing("a rounding of a part of a chain that reaches far beyond its edges"));
            }
            // Each border of its own is a face of its own
            let own = self.surfaces.iter().position(|known| *known == surface);
            let number = own.ok_or_else(|| Error::broken("a side without a face"))?;
            let surface_of = shapes.surfaces.get(surface as usize).cloned();
            let of = surface_of.ok_or_else(|| Error::broken("a side without a surface"))?;
            // Which way it looks is found out from its border
            self.parts.faces[number] = Some(Part { surface: of, flipped: false, loops: vec![border] });
            self.parts.chain(number)?;
            let loops = std::mem::take(&mut self.parts.face_mut(number)?.loops);
            for (i, border) in loops.into_iter().enumerate() {
                let mut face = self.parts.face(number)?.clone();
                face.loops = vec![border];
                if i == 0 {
                    self.parts.faces[number] = Some(face);
                } else {
                    self.parts.faces.push(Some(face));
                    self.surfaces.push(surface);
                    self.parts.changed.insert(self.parts.faces.len() - 1);
                }
            }
        }
        Ok(())
    }

    /// Do two edges on the same faces run between the same corners, close to each other?
    fn is_same(&self, one: usize, two: usize) -> bool {
        let [a, b] = [one, two].map(|edge| &self.parts.edges[edge]);
        let ends = [a, b].map(|edge| (edge.start.min(edge.end), edge.start.max(edge.end)));
        let closed = a.start == a.end && b.start == b.end;
        let near = |p: Vec3, curve: &Segment| (curve.curve.point(curve.nearest(p)) - p).length() <= NEAR;
        let curves = a.curve.as_ref().zip(b.curve.as_ref());
        (closed || ends[0] == ends[1]) && curves.is_some_and(|(a, b)| near(middle(a), b) && near(middle(b), a))
    }
}

/// Where a curve goes through a plane close to a place.
fn pass(curve: &Segment, plane: &Frame, near: Vec3) -> Vec3 {
    let mut t = curve.nearest(near);
    let off = |t: f64| (curve.curve.point(t) - plane.origin).dot(plane.z);
    for _ in 0..STEPS {
        let slope = curve.curve.derivatives(t)[1].dot(plane.z);
        let step = off(t) / slope;
        if !step.is_finite() || step.abs() > 1.0 {
            break;
        }
        t -= step;
        if step.abs() < 1e-14 {
            break;
        }
    }
    let found = curve.curve.point(t);
    if (found - near).length() <= 2.0 * NEAR { found } else { near }
}
