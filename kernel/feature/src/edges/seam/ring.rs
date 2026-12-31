// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges in the order in which a ball rolls along them.

use super::super::site::Sights;
use super::super::turning::{Kind, Turning};
use super::super::{agree, missing};
use super::branch::{NO_ROOM, branch, crowded, mixed};
use super::growing::{Laws, alone};
use super::law::Law;
use super::rest::{Rest, corners};
use super::turned::Across;
use body::{Shapes, Topology};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;
use std::rc::Rc;

/// Edges that go on into each other and get the same radius.
#[derive(Clone, Debug)]
pub(super) struct Ring {
    /// In walking order, each with "walked from its start to its end".
    pub edges: Vec<(u32, bool)>,
    /// The faces on the left and on the right of each edge, seen from outside of the body.
    pub faces: Vec<[u32; 2]>,
    /// There is material inside of the edges and air around them, and not the other way round.
    pub outer: bool,
    /// The radius, or the smallest one where it changes.
    pub radius: f64,
    /// How the radius changes along the edges, if it does.
    pub law: Option<Rc<Law>>,
    /// The chain comes back to where it begins.
    pub closed: bool,
    /// The side of a raised part of the body at which the chain ends, at its beginning and at its end, where the edge
    /// goes straight on on the other side.
    pub across: [Option<Across>; 2],
    /// The balls on which it begins and ends, in corners where three chains meet.
    pub rests: [Option<Rest>; 2],
}

impl Ring {
    /// The corner of the body at the beginning of the chain (0) or at its end (1).
    pub fn corner(&self, topology: &Topology, end: usize) -> Option<u32> {
        let (edge, forward) = if end == 0 { self.edges.first()? } else { self.edges.last()? };
        let corners = topology.edges[*edge as usize].corners?;
        Some(corners[usize::from(*forward == (end == 1))])
    }

    /// 1 where the ball lies in the air, -1 where it lies in the material.
    pub fn sign(&self) -> f64 {
        if self.outer { -1.0 } else { 1.0 }
    }

    /// The same chain walked the other way.
    pub fn turned(&self) -> Ring {
        let edges = self.edges.iter().rev().map(|(edge, forward)| (*edge, !forward)).collect();
        let faces = self.faces.iter().rev().map(|[left, right]| [*right, *left]).collect();
        let ([first, last], [begin, end]) = (self.across, self.rests);
        let law = self.law.as_ref().map(|law| Rc::new(law.turned()));
        Ring { edges, faces, across: [last, first], rests: [end, begin], law, ..*self }
    }

    /// The place at a part of an edge, from 0 to 1 in walking order, and the way forward there.
    pub fn at(&self, topology: &Topology, number: usize, part: f64) -> Result<(Vec3, Vec3)> {
        let (edge, forward) = self.edges[number];
        let curve = &topology.edges[edge as usize].curve;
        let part = if forward { part } else { 1.0 - part };
        let at = curve.start + (curve.end - curve.start) * part;
        let along = curve.curve.tangent(at).ok_or_else(|| Error::broken("an edge stands still"))?;
        let with = (curve.end >= curve.start) == forward;
        Ok((curve.curve.point(at), if with { along } else { -along }))
    }

    /// The same part of an edge, or one between the balls that rest at the ends of the chain where it lies behind one.
    /// A ball that begins its way behind the place where it rests never comes by there.
    pub fn between_rests(&self, topology: &Topology, number: usize, part: f64) -> f64 {
        let (edge, forward) = self.edges[number];
        let curve = &topology.edges[edge as usize].curve;
        let at = |end: usize, without: f64| {
            let here = number == if end == 0 { 0 } else { self.edges.len() - 1 };
            let Some(rest) = self.rests[end].as_ref().filter(|_| here) else { return without };
            let part = (curve.nearest(rest.centre()) - curve.start) / (curve.end - curve.start);
            (if forward { part } else { 1.0 - part }).clamp(0.0, 1.0)
        };
        let (low, high) = (at(0, 0.0), at(1, 1.0));
        if low >= high || (low < part && part < high) { part } else { low + part * (high - low) }
    }
}

/// `laws` are the edges among them whose radius changes.
pub(super) fn rings(shapes: &Shapes, topology: &Topology, edges: &[(u32, f64)], laws: Laws) -> Result<Vec<Ring>> {
    alone(topology, edges, &laws)?;
    let changing = |edge: &u32| laws.iter().any(|(own, _)| own.contains(edge));
    let mut left: Vec<(u32, f64)> = edges.iter().filter(|(edge, _)| !changing(edge)).copied().collect();
    let mut rings = Vec::new();
    let tips = corners(shapes, topology, &left)?;
    if !tips.is_empty() && crowded(shapes, topology, edges)? {
        return Err(Error::refused(NO_ROOM));
    }
    while !left.is_empty() {
        match ring(shapes, topology, edges, &mut left, &tips)? {
            Some(parts) => rings.extend(parts),
            None => return Err(branch(shapes, topology, edges)?),
        }
    }
    for (own, law) in laws {
        let radius = law.smallest();
        let mut left: Vec<(u32, f64)> = own.iter().map(|edge| (*edge, radius)).collect();
        while !left.is_empty() {
            let parts = ring(shapes, topology, edges, &mut left, &BTreeSet::new())?;
            let parts = parts.ok_or_else(|| Error::broken("a chain of edges that branches"))?;
            for part in parts {
                let ring = Ring { law: Some(Rc::new(law.part(&part.edges))), ..part };
                let count = ring.edges.len();
                for number in (0..count).filter(|number| ring.closed || number + 1 < count) {
                    let next = (number + 1) % count;
                    if !agree(ring.at(topology, number, 1.0)?.1, ring.at(topology, next, 0.0)?.1) {
                        return Err(missing("a rounding whose radius changes along edges that meet at an angle"));
                    }
                }
                rings.push(ring);
            }
        }
    }
    Ok(rings)
}

/// Takes one chain out of the edges that are left. None where they branch. A chain that is an outer edge in one part and
/// an inner one in another gives a ring for each part.
fn ring(
    shapes: &Shapes,
    topology: &Topology,
    all: &[(u32, f64)],
    left: &mut Vec<(u32, f64)>,
    tips: &BTreeSet<u32>,
) -> Result<Option<Vec<Ring>>> {
    let (first, radius) = left.remove(0);
    let mut edges = vec![(first, true)];
    let mut closed = topology.edges[first as usize].corners.is_none_or(|ends| !tips.contains(&ends[0]));
    if let Some([start, end]) = topology.edges[first as usize].corners
        && start != end
    {
        let Some(last) = follow(topology, left, (end, start), radius, &mut edges, tips)? else { return Ok(None) };
        closed = last == start && !tips.contains(&start);
        if !closed {
            let mut before = Vec::new();
            if follow(topology, left, (start, last), radius, &mut before, tips)?.is_none() {
                return Ok(None);
            }
            edges = before.into_iter().rev().map(|(edge, forward)| (edge, !forward)).chain(edges).collect();
        }
    }
    let mut sights = Sights::new(shapes, topology);
    let mut faces = Vec::new();
    let mut outer = Vec::new();
    for (edge, forward) in &edges {
        let curve = &topology.edges[*edge as usize].curve;
        let sight = sights.at(*edge, (curve.start + curve.end) / 2.0)?;
        outer.push(sight.outer());
        let on = |backwards: bool| {
            let walks = |face: &u32| {
                let mut steps = topology.faces[*face as usize].loops.iter().flat_map(|border| &border.edges);
                steps.any(|step| *step == (*edge, backwards))
            };
            let faces = &topology.edges[*edge as usize].faces;
            faces.iter().copied().find(walks).ok_or_else(|| Error::broken("a face does not know its own edge"))
        };
        // A face lies on the left of its border.
        faces.push([on(!forward)?, on(*forward)?]);
    }
    let mut rings = if outer.iter().any(|one| *one != outer[0]) {
        if let Some(error) = mixed(shapes, topology, all)? {
            return Err(error);
        }
        parted(edges, faces, &outer, radius, closed)
    } else {
        vec![Ring { edges, faces, outer: outer[0], radius, closed, law: None, across: [None; 2], rests: [None; 2] }]
    };
    for number in 0..rings.len() {
        // A closed chain comes back to its first part
        let next = (number + 1) % rings.len();
        let (one, other) = (&rings[number], &rings[next]);
        let (Some((before, _)), Some((after, _))) = (one.edges.last(), other.edges.first()) else { continue };
        let meet = one.corner(topology, 1).filter(|corner| Some(*corner) == other.corner(topology, 0));
        let Some(corner) = meet.filter(|_| one.outer != other.outer) else { continue };
        let turning = Turning::new(shapes, topology, corner, [*before, *after])?;
        turning.check()?;
        if turning.kind == Kind::Raised {
            let across = raised(topology, corner, [*before, *after])?;
            rings[number].across[1] = Some(across);
            rings[next].across[0] = Some(across);
        }
    }
    for ring in rings.iter_mut().filter(|ring| !ring.closed) {
        for end in 0..2 {
            if let Some(corner) = ring.corner(topology, end).filter(|corner| tips.contains(corner)) {
                ring.rests[end] = Some(Rest::new(shapes, topology, ring, corner)?);
            }
        }
    }
    for ring in rings.iter().filter(|ring| !ring.closed) {
        for number in 1..ring.edges.len() {
            let (before, after) = (ring.at(topology, number - 1, 1.0)?.1, ring.at(topology, number, 0.0)?.1);
            if !agree(before, after) {
                return Err(missing("a rounding along an ellipse or a spline and an edge that meets it at an angle"));
            }
        }
    }
    Ok(Some(rings))
}

/// The parts of a chain between the places where its edges change from outer to inner ones or back.
fn parted(
    mut edges: Vec<(u32, bool)>,
    mut faces: Vec<[u32; 2]>,
    outer: &[bool],
    radius: f64,
    closed: bool,
) -> Vec<Ring> {
    let mut outer = outer.to_vec();
    if closed && let Some(change) = (1..outer.len()).find(|number| outer[number - 1] != outer[*number]) {
        edges.rotate_left(change);
        faces.rotate_left(change);
        outer.rotate_left(change);
    }
    let mut parts: Vec<Ring> = Vec::new();
    for ((edge, faces), outer) in edges.into_iter().zip(faces).zip(outer) {
        match parts.last_mut().filter(|part| part.outer == outer) {
            Some(part) => {
                part.edges.push(edge);
                part.faces.push(faces);
            }
            None => {
                let (edges, faces) = (vec![edge], vec![faces]);
                parts.push(Ring {
                    edges,
                    faces,
                    outer,
                    radius,
                    closed: false,
                    law: None,
                    across: [None; 2],
                    rests: [None; 2],
                });
            }
        }
    }
    parts
}

/// The side of the raised part that begins at a corner between two edges in one line.
fn raised(topology: &Topology, corner: u32, edges: [u32; 2]) -> Result<Across> {
    let odd = || missing("a rounding that ends at a raised part of the body of this shape");
    let of = edges.map(|edge| &topology.edges[edge as usize].faces);
    let here = topology.edges.iter().filter(|edge| edge.corners.is_some_and(|ends| ends.contains(&corner)));
    let mut faces: Vec<u32> = here.clone().flat_map(|edge| &edge.faces).copied().collect();
    faces.sort_unstable();
    faces.dedup();
    let shared = faces.iter().copied().filter(|face| of.iter().all(|own| own.contains(face)));
    let between = faces.iter().copied().filter(|face| of.iter().all(|own| !own.contains(face)));
    let (shared, between): (Vec<u32>, Vec<u32>) = (shared.collect(), between.collect());
    match (here.count(), &shared[..], &between[..]) {
        (4, &[beside], &[face]) => Ok(Across { face, beside }),
        _ => Err(odd()),
    }
}

/// Walks from a corner along the edges that are left, until there is none or the other corner is reached. Returns the
/// corner where the walk ends, None where the edges branch. It also ends at the `tips`, where a ball rests.
fn follow(
    topology: &Topology,
    left: &mut Vec<(u32, f64)>,
    (mut at, goal): (u32, u32),
    radius: f64,
    edges: &mut Vec<(u32, bool)>,
    tips: &BTreeSet<u32>,
) -> Result<Option<u32>> {
    while at != goal && !tips.contains(&at) {
        let next = |(edge, _): &(u32, f64)| {
            let corners = topology.edges[*edge as usize].corners?;
            corners.iter().position(|corner| *corner == at).map(|end| (*edge, end == 0, corners[1 - end]))
        };
        let mut found = left.iter().enumerate().filter_map(|(place, edge)| Some((place, next(edge)?)));
        let Some((place, (edge, forward, other))) = found.next() else { break };
        if found.next().is_some() {
            return Ok(None);
        }
        if left.remove(place).1 != radius {
            return Err(missing("different radii on edges that go on into each other"));
        }
        edges.push((edge, forward));
        at = other;
    }
    Ok(Some(at))
}
