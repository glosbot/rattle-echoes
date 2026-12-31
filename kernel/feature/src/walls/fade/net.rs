// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces, edges and corners while some of them vanish: what hangs together with what, without any lengths.

use body::Topology;
use geom::{Curve, Segment};
use std::f64::consts::TAU;

/// An edge as a face walks it: its number, and whether from its end to its start.
pub(super) type Side = (u32, bool);

/// A face at a corner: the side by which its border comes, and the one by which it goes on.
#[derive(Clone, Copy)]
pub(super) struct Wedge {
    pub face: usize,
    pub into: Side,
    pub out: Side,
}

/// A topology that loses faces, edges and corners and gets new ones. Numbers stay as they are until `finished`.
#[derive(Clone)]
pub(super) struct Net {
    pub topology: Topology,
    /// Which edges have faces that go on into each other.
    pub smooth: Vec<bool>,
    pub gone: Vec<bool>,
    /// For each edge the one that it is now; none when nothing is left of it.
    now: Vec<Option<u32>>,
    /// For each corner the one that it is now.
    corners: Vec<u32>,
}

/// What `finished` says of the old numbers.
pub(super) struct Numbers {
    pub edges: Vec<Option<u32>>,
    pub corners: Vec<u32>,
}

fn back((edge, backwards): Side) -> Side {
    (edge, !backwards)
}

impl Net {
    pub fn new(topology: &Topology, smooth: &[bool], gone: &[bool]) -> Net {
        Net {
            topology: topology.clone(),
            smooth: smooth.to_vec(),
            gone: gone.to_vec(),
            now: (0..topology.edges.len() as u32).map(Some).collect(),
            corners: (0..topology.corners.len() as u32).collect(),
        }
    }

    /// The edges that are left.
    pub fn edges(&self) -> impl Iterator<Item = u32> + '_ {
        let count = self.topology.edges.len() as u32;
        (0..count).filter(|edge| self.now[*edge as usize] == Some(*edge))
    }

    /// The faces that are left.
    pub fn faces(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.gone.len()).filter(|face| !self.gone[*face])
    }

    /// The sides of a face, border after border.
    pub fn sides(&self, face: usize) -> Vec<Side> {
        self.topology.faces[face].loops.iter().flat_map(|border| border.edges.iter().copied()).collect()
    }

    /// The face that walks an edge in this direction.
    pub fn walker(&self, side: Side) -> Option<usize> {
        let beside = &self.topology.edges[side.0 as usize].faces;
        beside
            .iter()
            .map(|face| *face as usize)
            .find(|face| self.topology.faces[*face].loops.iter().any(|border| border.edges.contains(&side)))
    }

    /// The face on the other side of a side.
    pub fn across(&self, side: Side) -> Option<usize> {
        self.walker(back(side))
    }

    /// The corner at the end of a side.
    pub fn end(&self, (edge, backwards): Side) -> Option<u32> {
        Some(self.topology.edges[edge as usize].corners?[usize::from(!backwards)])
    }

    /// The corner at its beginning.
    pub fn start(&self, side: Side) -> Option<u32> {
        self.end(back(side))
    }

    /// The corners that edges end at.
    pub fn used(&self) -> Vec<u32> {
        let mut all: Vec<u32> =
            self.edges().filter_map(|edge| self.topology.edges[edge as usize].corners).flatten().collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// The faces around a corner, each beside the next one, the edge between them behind the first; `None` where the
    /// border of a surface body ends, or the body only touches itself.
    pub fn around(&self, corner: u32) -> Option<Vec<Wedge>> {
        let mut all = Vec::new();
        for face in self.faces() {
            for border in &self.topology.faces[face].loops {
                for (i, into) in border.edges.iter().enumerate() {
                    if self.end(*into) == Some(corner) {
                        all.push(Wedge { face, into: *into, out: border.edges[(i + 1) % border.edges.len()] });
                    }
                }
            }
        }
        let mut result = vec![*all.first()?];
        while result.len() < all.len() {
            let next = back(result.last()?.out);
            result.push(*all.iter().find(|wedge| wedge.into == next)?);
        }
        (back(result.last()?.out) == result[0].into).then_some(result)
    }

    /// Two corners become one, the first.
    pub fn unite(&mut self, one: u32, two: u32) {
        if one == two {
            return;
        }
        let ends = self.topology.edges.iter_mut().filter_map(|edge| edge.corners.as_mut()).flatten();
        ends.chain(&mut self.corners).filter(|corner| **corner == two).for_each(|corner| *corner = one);
    }

    /// Nothing is left of an edge; its corners become one.
    pub fn shrink(&mut self, edge: u32) {
        if let Some([one, two]) = self.topology.edges[edge as usize].corners {
            self.unite(one, two);
        }
        self.forget(edge);
        for face in &mut self.topology.faces {
            for border in &mut face.loops {
                border.edges.retain(|side| side.0 != edge);
            }
        }
    }

    /// Nothing is left of an edge that no face walks any more.
    pub fn take_away(&mut self, edge: u32) {
        self.forget(edge);
    }

    /// The second of two sides, one after the other between the same faces, becomes a part of the first. `None` when
    /// they do not lie on one line or circle.
    pub fn unbend(&mut self, one: Side, two: Side) -> Option<()> {
        let [first, second] = [one, two].map(|side| self.topology.edges[side.0 as usize].curve.clone());
        let along = match (&first.curve, &second.curve) {
            (Curve::Line { origin, direction }, Curve::Line { origin: other, direction: way }) => {
                let beside = (*other - *origin).cross(*direction).length();
                (direction.cross(*way).length() < 1e-9 && beside < 1e-9 * (1.0 + (*other - *origin).length()))
                    .then_some(())
            }
            (Curve::Circle { frame, radius }, Curve::Circle { frame: other, radius: size }) => {
                let far = (frame.origin - other.origin).length().max((radius - size).abs());
                (far < 1e-9 && frame.z.cross(other.z).length() < 1e-9).then_some(())
            }
            _ => None,
        };
        along?;
        let (start, end) = (self.start(one)?, self.end(two)?);
        let edge = &mut self.topology.edges[one.0 as usize];
        if one.0 == two.0 || start == end {
            // It comes back to where it began
            let Curve::Circle { .. } = first.curve else { return None };
            edge.corners = None;
            edge.curve.end = edge.curve.start + TAU * (first.end - first.start).signum();
        } else {
            edge.corners = Some(if one.1 { [end, start] } else { [start, end] });
        }
        if one.0 != two.0 {
            for border in self.topology.faces.iter_mut().flat_map(|face| &mut face.loops) {
                border.edges.retain(|side| side.0 != two.0);
            }
            self.now.iter_mut().filter(|now| **now == Some(two.0)).for_each(|now| *now = Some(one.0));
        }
        Some(())
    }

    fn forget(&mut self, edge: u32) {
        self.now.iter_mut().filter(|now| **now == Some(edge)).for_each(|now| *now = None);
    }

    /// Takes borders without edges away, and the faces that have none left. Says whether there were any.
    pub fn sweep(&mut self) -> bool {
        let mut any = false;
        for (face, gone) in self.topology.faces.iter_mut().zip(&mut self.gone) {
            let before = face.loops.len();
            face.loops.retain(|border| !border.edges.is_empty());
            if face.loops.len() < before {
                any = true;
                *gone |= face.loops.is_empty();
            }
        }
        any
    }

    /// Two sides that lie on each other and run against each other become one edge between the faces across them. What
    /// lies between them, one face without width or two back to back, has to go afterwards. `None` at a free border.
    pub fn join(&mut self, one: Side, two: Side) -> Option<u32> {
        let [first, second] = [self.across(one)?, self.across(two)?];
        for (a, b) in [(self.start(one), self.end(two)), (self.end(one), self.start(two))] {
            if let (Some(a), Some(b)) = (a, b) {
                self.unite(a, b);
            }
        }
        for side in self.topology.faces[second].loops.iter_mut().flat_map(|border| &mut border.edges) {
            if *side == back(two) {
                *side = one;
            }
        }
        self.now.iter_mut().filter(|now| **now == Some(two.0)).for_each(|now| *now = Some(one.0));
        self.topology.edges[one.0 as usize].faces = vec![first as u32, second as u32];
        self.smooth[one.0 as usize] = false;
        Some(one.0)
    }

    /// Takes one border away from a face.
    pub fn drop_border(&mut self, face: usize, border: usize) {
        self.topology.faces[face].loops.remove(border);
        self.gone[face] |= self.topology.faces[face].loops.is_empty();
    }

    pub fn drop_face(&mut self, face: usize) {
        self.topology.faces[face].loops.clear();
        self.gone[face] = true;
    }

    /// An edge with the same face on both sides is none.
    pub fn dissolve(&mut self, edge: u32) {
        let Some(face) = self.topology.edges[edge as usize].faces.first().map(|face| *face as usize) else { return };
        let borders = &mut self.topology.faces[face].loops;
        let find = |borders: &[body::Loop], side: Side| {
            let at = |border: &body::Loop| border.edges.iter().position(|other| *other == side);
            borders.iter().enumerate().find_map(|(number, border)| Some((number, at(border)?)))
        };
        let (Some((a, i)), Some((b, j))) = (find(borders, (edge, false)), find(borders, (edge, true))) else { return };
        let turned = |border: &body::Loop, by: usize| {
            let mut edges = border.edges.clone();
            edges.rotate_left(by);
            edges[1..].to_vec()
        };
        let first = turned(&borders[a], i);
        if a == b {
            let cut = first.iter().position(|side| *side == (edge, true)).unwrap_or(first.len() - 1);
            borders.push(body::Loop { outer: borders[a].outer, edges: first[cut + 1..].to_vec() });
            borders[a].edges = first[..cut].to_vec();
        } else {
            let second = turned(&borders[b], j);
            borders[a].edges = [first, second].concat();
            borders[b].edges.clear();
        }
        self.forget(edge);
    }

    /// A new corner at a place.
    pub fn corner(&mut self, place: num::Vec3) -> u32 {
        self.topology.corners.push(place);
        self.corners.push(self.corners.len() as u32);
        self.corners.len() as u32 - 1
    }

    /// A new edge between two faces; it belongs to no border yet.
    pub fn edge(&mut self, curve: Segment, faces: [usize; 2], corners: [u32; 2]) -> u32 {
        let faces = faces.map(|face| face as u32).to_vec();
        self.topology.edges.push(body::Edge { curve, faces, corners: Some(corners), length: 0.0 });
        self.smooth.push(false);
        self.now.push(Some(self.now.len() as u32));
        self.now.len() as u32 - 1
    }

    /// Puts sides between two that a face walks one after the other.
    pub fn insert(&mut self, wedge: &Wedge, sides: &[Side]) {
        for border in &mut self.topology.faces[wedge.face].loops {
            let count = border.edges.len();
            let fits = |i: &usize| border.edges[*i] == wedge.into && border.edges[(i + 1) % count] == wedge.out;
            if let Some(i) = (0..count).find(fits) {
                border.edges.splice(i + 1..i + 1, sides.iter().copied());
                return;
            }
        }
    }

    /// Only what is left, with new numbers.
    pub fn finished(self) -> (Topology, Vec<bool>, Vec<bool>, Numbers) {
        let used = self.used();
        let new = |corner: u32| used.partition_point(|known| *known < corner) as u32;
        let mut edges = Vec::new();
        let mut smooth = Vec::new();
        let mut numbers = vec![None; self.topology.edges.len()];
        for number in self.edges() {
            let mut edge = self.topology.edges[number as usize].clone();
            edge.corners = edge.corners.map(|ends| ends.map(new));
            numbers[number as usize] = Some(edges.len() as u32);
            edges.push(edge);
            smooth.push(self.smooth[number as usize]);
        }
        let mut faces = self.topology.faces.clone();
        for side in faces.iter_mut().flat_map(|face| &mut face.loops).flat_map(|border| &mut border.edges) {
            side.0 = numbers[side.0 as usize].unwrap_or(side.0);
        }
        let old = self.now.iter().map(|now| numbers[(*now)? as usize]).collect();
        let last = (used.len() as u32).saturating_sub(1);
        let corners = self.corners.iter().map(|corner| new(*corner).min(last)).collect();
        let places = used.iter().map(|corner| self.topology.corners[*corner as usize]).collect();
        let topology = Topology { faces, edges, corners: places };
        (topology, smooth, self.gone, Numbers { edges: old, corners })
    }
}
