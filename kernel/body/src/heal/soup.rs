// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces taken apart: every face has its own copy of its outlines, and what they share is known by number only.

use super::{Change, Finding, Kind, LEAST, Limits};
use crate::exact::{self, Color, Loop};
use geom::{Curve, Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// Files round their numbers. What was off by less than this is put right without a word, in millimetres.
pub(super) const NOISE: f64 = 1e-5;

/// A side of an outline.
#[derive(Clone, Debug)]
pub(super) struct Way {
    /// Walked from its start to its end, as the outline does. Seen against the normal of the surface the face is on the left.
    pub curve: Segment,
    /// The nodes where it starts and ends, see `Soup::root`.
    pub ends: [usize; 2],
    /// Sides with the same number are the same edge.
    pub edge: usize,
    /// Whether it runs like the edge, or against it.
    pub forward: bool,
}

/// A closed outline, or one that is still to be closed.
#[derive(Clone, Debug, Default)]
pub(super) struct Ring {
    pub ways: Vec<Way>,
    /// It runs the other way than in the file.
    pub turned: bool,
}

/// A face.
#[derive(Clone, Debug)]
pub(super) struct Patch {
    /// Its number in the file.
    pub face: u32,
    pub name: String,
    pub color: Option<Color>,
    pub surface: Surface,
    /// The outside is behind the normal of the surface.
    pub flipped: bool,
    pub rings: Vec<Ring>,
    /// Outlines that are only a point.
    pub tips: Vec<usize>,
    /// The surface is closed so that both sides of an outline could be the face, and only the file says which.
    pub unsure: bool,
    /// It had a seam that lay beside its place and was taken out.
    pub seam: bool,
}

pub(super) struct Soup {
    /// Places as the file has them. Those that came together count as one node.
    pub points: Vec<Vec3>,
    parent: Vec<usize>,
    /// Which points belong to a node, for the first of them.
    members: Vec<Vec<usize>>,
    /// The place of a node, for the first of its points.
    pub place: Vec<Vec3>,
    pub patches: Vec<Patch>,
    pub limits: Limits,
    pub changes: Vec<Change>,
    pub edges: usize,
    /// The sides that a loop at a corner had when it was cut off.
    pub lost: Vec<Segment>,
}

impl Way {
    pub fn reversed(&self) -> Way {
        let [a, b] = self.ends;
        Way { curve: self.curve.reversed(), ends: [b, a], edge: self.edge, forward: !self.forward }
    }

    pub fn middle(&self) -> Vec3 {
        self.at(0.5)
    }

    /// The point after a share of its parameters.
    pub fn at(&self, share: f64) -> Vec3 {
        self.curve.curve.point(self.curve.start + (self.curve.end - self.curve.start) * share)
    }

    /// The largest distance from a point of this one to the other one.
    pub fn off(&self, other: &Segment) -> f64 {
        let count = self.looks();
        let far = |i: usize| {
            let p = self.at(i as f64 / count as f64);
            (other.curve.point(other.nearest(p)) - p).length()
        };
        (0..=count).map(far).fold(0.0, f64::max)
    }

    /// In how many steps a comparison goes along it.
    pub fn looks(&self) -> usize {
        match &self.curve.curve {
            Curve::Line { .. } => 2,
            Curve::Circle { .. } | Curve::Ellipse { .. } => 12,
            Curve::Spline(spline) => (2 * spline.points.len()).clamp(8, 200),
        }
    }

    /// Whether another one that lies beside it runs the other way.
    pub fn against(&self, other: &Segment) -> bool {
        let sign = |curve: &Segment| if curve.end < curve.start { -1.0 } else { 1.0 };
        let sum: f64 = (1..8)
            .map(|i| {
                let t = self.curve.start + (self.curve.end - self.curve.start) * f64::from(i) / 8.0;
                let own = self.curve.curve.tangent(t).unwrap_or(Vec3::ZERO) * sign(&self.curve);
                let near = other.nearest(self.curve.curve.point(t));
                own.dot(other.curve.tangent(near).unwrap_or(Vec3::ZERO) * sign(other))
            })
            .sum();
        sum < 0.0
    }
}

impl Ring {
    pub fn turn(&mut self) {
        self.ways = self.ways.iter().rev().map(Way::reversed).collect();
        self.turned = !self.turned;
    }
}

impl Patch {
    pub fn ways(&self) -> impl Iterator<Item = &Way> {
        self.rings.iter().flat_map(|ring| &ring.ways)
    }

    pub fn ways_mut(&mut self) -> impl Iterator<Item = &mut Way> {
        self.rings.iter_mut().flat_map(|ring| &mut ring.ways)
    }

    /// Some points of its outlines.
    pub fn near(&self) -> Vec<Vec3> {
        self.ways().flat_map(|way| [way.at(0.0), way.middle()]).collect()
    }
}

impl Soup {
    pub fn new(exact: &exact::Body, limits: &Limits) -> Result<Soup> {
        if exact.faces.is_empty() {
            return Err(Error::refused("heal: the body has no faces"));
        }
        if let Some(i) = exact.corners.iter().position(|p| !p.is_finite()) {
            return Err(Error::refused(format!("heal: corner {i} is infinite or not a number")));
        }
        let mut soup = Soup {
            points: exact.corners.clone(),
            parent: (0..exact.corners.len()).collect(),
            members: (0..exact.corners.len()).map(|i| vec![i]).collect(),
            place: exact.corners.clone(),
            patches: Vec::with_capacity(exact.faces.len()),
            limits: *limits,
            changes: Vec::new(),
            edges: exact.edges.len(),
            lost: Vec::new(),
        };
        let mut ends = Vec::with_capacity(exact.edges.len());
        for (i, edge) in exact.edges.iter().enumerate() {
            let count = exact.corners.len() as u32;
            if edge.start >= count || edge.end >= count {
                return Err(Error::refused(format!("heal: edge {i} names a corner that does not exist")));
            }
            edge.curve.check().map_err(|why| Error::refused(format!("heal: edge {i}: {why}")))?;
            inside(&edge.curve).map_err(|why| Error::refused(format!("heal: edge {i}: {why}")))?;
            // An end that is too far from its corner for the two to be brought together has a node of its own
            ends.push([(edge.start, edge.curve.start_point()), (edge.end, edge.curve.end_point())].map(
                |(corner, p)| {
                    let corner = corner as usize;
                    if (p - exact.corners[corner]).length() <= limits.reach { corner } else { soup.node(p) }
                },
            ));
        }
        for (number, face) in exact.faces.iter().enumerate() {
            let wrong = |why: &str| Error::refused(format!("heal: face {number}: {why}"));
            face.surface.check().map_err(wrong)?;
            let (mut rings, mut tips) = (Vec::new(), Vec::new());
            for border in &face.loops {
                match border {
                    Loop::Corner(corner) if (*corner as usize) < exact.corners.len() => tips.push(*corner as usize),
                    Loop::Corner(_) => return Err(wrong("it names a corner that does not exist")),
                    Loop::Edges(sides) => {
                        let mut ring = Ring::default();
                        for side in sides {
                            let Some(edge) = exact.edges.get(side.edge as usize) else {
                                return Err(wrong("it names an edge that does not exist"));
                            };
                            let id = side.edge as usize;
                            let way = Way { curve: edge.curve.clone(), ends: ends[id], edge: id, forward: true };
                            ring.ways.push(if side.forward { way } else { way.reversed() });
                        }
                        if !ring.ways.is_empty() {
                            rings.push(ring);
                        }
                    }
                }
            }
            if face.flipped {
                // Seen from the side to which the normal points
                for ring in &mut rings {
                    ring.ways = ring.ways.iter().rev().map(Way::reversed).collect();
                }
            }
            soup.patches.push(Patch {
                face: number as u32,
                name: face.name.clone(),
                color: face.color.clone(),
                surface: face.surface.clone(),
                flipped: face.flipped,
                rings,
                tips,
                unsure: false,
                seam: false,
            });
        }
        Ok(soup)
    }

    /// A new node.
    pub fn node(&mut self, p: Vec3) -> usize {
        self.points.push(p);
        self.place.push(p);
        self.parent.push(self.parent.len());
        self.members.push(vec![self.members.len()]);
        self.points.len() - 1
    }

    /// A new number for an edge.
    pub fn edge(&mut self) -> usize {
        self.edges += 1;
        self.edges - 1
    }

    /// The node to which a point belongs.
    pub fn root(&self, mut i: usize) -> usize {
        while self.parent[i] != i {
            i = self.parent[i];
        }
        i
    }

    /// Where the node of a point lies.
    pub fn at(&self, i: usize) -> Vec3 {
        self.place[self.root(i)]
    }

    pub fn ends(&self, way: &Way) -> [usize; 2] {
        way.ends.map(|end| self.root(end))
    }

    /// Makes two nodes one, unless points would come together that are farther from each other than the reach.
    pub fn merge(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.root(a), self.root(b));
        if a == b {
            return true;
        }
        let limit = self.limits.reach + LEAST * 1e-3;
        let far = |i: &usize, j: &usize| (self.points[*i] - self.points[*j]).length() > limit;
        if self.members[a].iter().any(|i| self.members[b].iter().any(|j| far(i, j))) {
            return false;
        }
        let (first, second) = (a.min(b), a.max(b));
        self.parent[second] = first;
        let more = std::mem::take(&mut self.members[second]);
        self.members[first].extend(more);
        true
    }

    /// The largest way from a point of the node to a place.
    pub fn moves(&self, node: usize, to: Vec3) -> f64 {
        self.members[self.root(node)].iter().map(|i| (self.points[*i] - to).length()).fold(0.0, f64::max)
    }

    /// Writes down what was repaired.
    pub fn log(&mut self, kind: Kind, face: Option<u32>, place: Vec3, size: f64, moved: f64) {
        self.changes.push(Change { finding: Finding { kind, face, place, size }, moved });
    }

    /// For each edge the sides that go along it, as numbers of the patch, the ring and the side.
    pub fn sides(&self) -> BTreeMap<usize, Vec<[usize; 3]>> {
        let mut result: BTreeMap<usize, Vec<[usize; 3]>> = BTreeMap::new();
        for (p, patch) in self.patches.iter().enumerate() {
            for (r, ring) in patch.rings.iter().enumerate() {
                for (w, way) in ring.ways.iter().enumerate() {
                    result.entry(way.edge).or_default().push([p, r, w]);
                }
            }
        }
        result
    }

    pub fn way(&self, [p, r, w]: [usize; 3]) -> &Way {
        &self.patches[p].rings[r].ways[w]
    }

    /// Divides every side of an edge near some places, each with its node. They have to lie inside of it.
    pub fn divide(&mut self, edge: usize, stops: &[(Vec3, usize)]) -> Result<()> {
        // The numbers of the pieces, along the direction of the edge
        let pieces: Vec<usize> = (0..=stops.len()).map(|_| self.edge()).collect();
        for patch in &mut self.patches {
            for ring in &mut patch.rings {
                if ring.ways.iter().all(|way| way.edge != edge) {
                    continue;
                }
                let mut ways = Vec::with_capacity(ring.ways.len() + stops.len());
                for way in ring.ways.drain(..) {
                    if way.edge != edge {
                        ways.push(way);
                        continue;
                    }
                    let mut at: Vec<(f64, usize)> =
                        stops.iter().map(|(p, node)| (way.curve.nearest(*p), *node)).collect();
                    let sign = if way.curve.end < way.curve.start { -1.0 } else { 1.0 };
                    at.sort_by(|a, b| (a.0 * sign).total_cmp(&(b.0 * sign)));
                    let (mut from, mut node) = (way.curve.start, way.ends[0]);
                    let count = at.len();
                    for (i, (to, next)) in at.into_iter().chain([(way.curve.end, way.ends[1])]).enumerate() {
                        let curve = way.curve.cut(from, to).map_err(|error| {
                            let p = way.curve.curve.point(from);
                            Error::refused(format!("heal: an edge at {} cannot be divided: {}", spot(p), error.text))
                        })?;
                        let number = if way.forward { pieces[i] } else { pieces[count - i] };
                        ways.push(Way { curve, ends: [node, next], edge: number, forward: way.forward });
                        (from, node) = (to, next);
                    }
                }
                ring.ways = ways;
            }
        }
        Ok(())
    }
}

/// A place for a message.
pub(super) fn spot(p: Vec3) -> String {
    format!("({:.4}, {:.4}, {:.4})", p.x, p.y, p.z)
}

/// Says no to a piece of a spline that is longer than the spline. By a rounding error it may be.
fn inside(curve: &Segment) -> std::result::Result<(), &'static str> {
    let geom::Curve::Spline(spline) = &curve.curve else { return Ok(()) };
    let (low, high) = spline.domain();
    let more = 1e-9 * (high - low);
    let within = |t: f64| (low - more..=high + more).contains(&t);
    if within(curve.start) && within(curve.end) { Ok(()) } else { Err("it goes on beyond the end of its spline") }
}
