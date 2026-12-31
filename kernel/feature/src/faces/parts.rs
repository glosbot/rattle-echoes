// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces, edges and corners of a body in a form that can be changed, and the way back to a body.

use super::check;
use super::crumbs::swept;
use super::curves::{CLOSE, Room, extended};
use body::exact::{self, Loop};
use body::{Body, Shapes, Topology, faces, measure};
use geom::{Curve, Segment, Surface, angle_near};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// An edge as a face walks it: the face lies on the left, seen from outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Side {
    pub edge: usize,
    pub forward: bool,
}

impl Side {
    pub fn back(self) -> Side {
        Side { forward: !self.forward, ..self }
    }
}

/// The part of a surface that belongs to the body.
#[derive(Clone, Debug)]
pub(crate) struct Part {
    pub surface: Surface,
    /// Outside is against the normal of the surface.
    pub flipped: bool,
    pub loops: Vec<Vec<Side>>,
}

/// Where two faces meet.
#[derive(Clone, Debug)]
pub(crate) struct Edge {
    /// `None` as long as only its ends are known.
    pub curve: Option<Segment>,
    /// The curve is that of before, and tells only in which direction the edge runs.
    pub stale: bool,
    pub start: usize,
    pub end: usize,
    /// A place that it should pass closely, when there are several ways from start to end.
    pub near: Vec3,
}

/// A body as faces that name their edges, and edges that name their corners. Faces and edges keep their numbers when others
/// go: those of the topology that it was made from.
#[derive(Clone, Debug)]
pub(crate) struct Parts {
    pub faces: Vec<Option<Part>>,
    pub edges: Vec<Edge>,
    pub corners: Vec<Vec3>,
    /// Faces that are not what they were.
    pub changed: BTreeSet<usize>,
    /// For each skin of the old body its faces, and whether it encloses material.
    pub skins: Vec<(Vec<usize>, bool)>,
    pub room: Room,
    /// What the body has that these parts are taken from, in mm³.
    pub volume: f64,
}

impl Parts {
    pub fn new(shapes: &Shapes, body: &Body, topology: &Topology) -> Result<Parts> {
        let mut corners = topology.corners.clone();
        let mut edges = Vec::with_capacity(topology.edges.len());
        for edge in &topology.edges {
            if edge.faces.len() != 2 {
                return Err(Error::argument("the body has an open edge, so it is no solid"));
            }
            let [start, end] = match edge.corners {
                Some(ends) => ends.map(|i| i as usize),
                None => {
                    corners.push(edge.curve.start_point());
                    [corners.len() - 1; 2]
                }
            };
            let near = middle(&edge.curve);
            edges.push(Edge { curve: Some(edge.curve.clone()), stale: false, start, end, near });
        }
        let mut parts = Vec::with_capacity(topology.faces.len());
        for face in &topology.faces {
            let surface = shapes.surfaces.get(face.surface as usize);
            let surface = surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?;
            let side = |&(edge, back): &(u32, bool)| Side { edge: edge as usize, forward: !back };
            let loops = face.loops.iter().map(|border| border.edges.iter().map(side).collect()).collect();
            parts.push(Some(Part { surface: surface.clone(), flipped: face.reversed, loops }));
        }
        let skins = check::skins(&body.mesh, topology)?;
        let room = Room::around(&body.mesh.points);
        let volume = measure(shapes, body)?.volume;
        Ok(swept(Parts { faces: parts, edges, corners, changed: BTreeSet::new(), skins, room, volume }))
    }

    pub fn face(&self, number: usize) -> Result<&Part> {
        self.faces.get(number).and_then(Option::as_ref).ok_or_else(|| Error::broken("a face that is gone"))
    }

    pub fn face_mut(&mut self, number: usize) -> Result<&mut Part> {
        self.changed.insert(number);
        self.faces.get_mut(number).and_then(Option::as_mut).ok_or_else(|| Error::broken("a face that is gone"))
    }

    /// For every way along an edge the face that walks it, with the number of the loop and the place in it.
    pub fn owners(&self) -> BTreeMap<Side, (usize, usize, usize)> {
        let mut result = BTreeMap::new();
        for (number, face) in self.faces.iter().enumerate() {
            for (l, border) in face.iter().flat_map(|face| &face.loops).enumerate() {
                for (i, side) in border.iter().enumerate() {
                    result.insert(*side, (number, l, i));
                }
            }
        }
        result
    }

    /// The corner where a side begins.
    pub fn from(&self, side: Side) -> usize {
        let edge = &self.edges[side.edge];
        if side.forward { edge.start } else { edge.end }
    }

    /// The corner where a side ends.
    pub fn to(&self, side: Side) -> usize {
        self.from(side.back())
    }

    pub fn corner(&mut self, at: Vec3) -> usize {
        self.corners.push(at);
        self.corners.len() - 1
    }

    pub fn edge(&mut self, start: usize, end: usize, near: Vec3) -> usize {
        self.edges.push(Edge { curve: None, stale: false, start, end, near });
        self.edges.len() - 1
    }

    /// The normal out of the body on one of its faces, at the place next to a point.
    pub fn outwards(&self, face: usize, p: Vec3) -> Option<Vec3> {
        let face = self.faces.get(face)?.as_ref()?;
        let foot = face.surface.nearest(p);
        face.surface.normal(foot.u, foot.v).map(|n| if face.flipped { -n } else { n })
    }

    /// The faces on both sides of an edge pass into each other without a corner: less than half a degree everywhere.
    pub fn smooth(&self, edge: usize, faces: [usize; 2]) -> bool {
        let Some(curve) = &self.edges[edge].curve else { return false };
        [0.1, 0.5, 0.9].iter().all(|share| {
            let p = curve.curve.point(curve.start + (curve.end - curve.start) * share);
            match faces.map(|face| self.outwards(face, p)) {
                [Some(a), Some(b)] => a.cross(b).length() < 0.0087 && a.dot(b) > 0.0,
                _ => false,
            }
        })
    }

    /// Gives an edge whose ends have moved its curve. `turns` allows it to run the other way afterwards.
    pub fn follow(&mut self, number: usize, faces: [usize; 2], turns: bool) -> Result<()> {
        let edge = self.edges[number].clone();
        let [from, to] = [edge.start, edge.end].map(|i| self.corners[i]);
        let closed = edge.start == edge.end;
        if let Some(old) = edge.curve.as_ref().filter(|_| !edge.stale) {
            match stretched(old, from, to, closed) {
                Some(curve) if turns || (curve.end - curve.start) * (old.end - old.start) > 0.0 => {
                    self.edges[number].curve = Some(curve);
                    return Ok(());
                }
                // It would have to run backwards
                Some(_) => return Err(apart(faces, from)),
                None => {}
            }
        }
        let [a, b] = [self.face(faces[0])?.surface.clone(), self.face(faces[1])?.surface.clone()];
        let ways = self.room.ways(&a, &b, from, to, closed, edge.near);
        let mut way = ways.into_iter().next().ok_or_else(|| apart(faces, edge.near))?;
        if closed && let Some(first) = way.first_mut() {
            if edge.curve.is_some_and(|old| run(&old, middle(&old)).dot(run(first, edge.near)) < 0.0) {
                *first = first.reversed();
            }
            self.corners[edge.start] = first.start_point();
        }
        self.edges[number].stale = false;
        self.put(number, way);
        Ok(())
    }

    /// Gives an edge its curve; one of several pieces makes more edges out of it.
    pub fn put(&mut self, number: usize, mut way: Vec<Segment>) {
        let last = way.pop();
        let owners = if way.is_empty() { BTreeMap::new() } else { self.owners() };
        let end = self.edges[number].end;
        for (i, piece) in way.into_iter().enumerate() {
            let middle = self.corner(piece.end_point());
            let near = piece.end_point();
            if i == 0 {
                self.edges[number].curve = Some(piece);
                self.edges[number].end = middle;
            }
            let next = self.edge(middle, end, near);
            for forward in [true, false] {
                let Some(&(face, l, _)) = owners.get(&Side { edge: number, forward }) else { continue };
                let Some(face) = &mut self.faces[face] else { continue };
                let border = &mut face.loops[l];
                if let Some(at) = border.iter().position(|side| *side == Side { edge: number, forward }) {
                    border.insert(if forward { at + 1 } else { at }, Side { edge: next, forward });
                }
            }
            self.edges[next].curve.clone_from(&last);
        }
        if self.edges[number].end == end {
            self.edges[number].curve = last;
        }
    }

    /// The body of these faces. It is refused when they do not close, or when the body would cross itself.
    pub fn body(&self, shapes: &mut Shapes) -> Result<Body> {
        let mut parts = self.clone();
        parts.turn();
        let used: BTreeSet<usize> =
            parts.faces.iter().flatten().flat_map(|face| face.loops.iter().flatten().map(|side| side.edge)).collect();
        let numbers: BTreeMap<usize, u32> = used.iter().zip(0..).map(|(edge, new)| (*edge, new)).collect();
        let mut exact = exact::Body { solid: true, corners: parts.corners.clone(), ..exact::Body::default() };
        for edge in &used {
            let Edge { curve, start, end, near, .. } = &parts.edges[*edge];
            let curve = curve.clone().ok_or_else(|| Error::broken("an edge without a curve"))?;
            if curve.length() < 1e-5 {
                return Err(Error::refused(format!("an edge vanishes near {}", place(*near))));
            }
            exact.edges.push(exact::Edge { curve, start: *start as u32, end: *end as u32 });
        }
        let mut names = Vec::new();
        for (number, face) in parts.faces.iter().enumerate() {
            let Some(face) = face else { continue };
            let side = |side: &Side| exact::Side { edge: numbers[&side.edge], forward: side.forward };
            let loops = face.loops.iter().map(|border| Loop::Edges(border.iter().map(side).collect())).collect();
            let surface = parts.reaching(face);
            exact.faces.push(exact::Face { name: String::new(), color: None, surface, flipped: face.flipped, loops });
            names.push(number);
        }
        exact.shells.push(exact::Shell { closed: true, faces: (0..exact.faces.len() as u32).collect() });
        parts.apart()?;
        // A trial that fails leaves nothing behind in the table
        let mut table = shapes.clone();
        let body = faces::body(&mut table, &exact)?;
        check::sound(&table, &body, &parts, &names)?;
        *shapes = table;
        Ok(body)
    }

    /// Refuses faces whose borders touch or cross each other, or lie outside of each other.
    pub fn apart(&self) -> Result<()> {
        if let Some((face, at)) = check::touching(self) {
            return Err(Error::refused(format!("two borders of face {face} touch or cross near {}", place(at))));
        }
        match check::outside(self) {
            Some((face, at)) => {
                Err(Error::refused(format!("a border would lie outside of face {face} near {}", place(at))))
            }
            None => Ok(()),
        }
    }

    /// The surface of a face: a spline surface goes on where the face now ends beyond it.
    pub fn reaching(&self, face: &Part) -> Surface {
        if let Surface::Spline(spline) = &face.surface {
            let beyond = face.loops.iter().flatten().any(|side| {
                let ends = self.edges[side.edge].curve.iter().flat_map(|curve| {
                    [0.0, 0.25, 0.5, 0.75, 1.0]
                        .map(|share| curve.curve.point(curve.start + (curve.end - curve.start) * share))
                });
                ends.into_iter().any(|p| {
                    let foot = spline.nearest(p);
                    (spline.point(foot.u, foot.v) - p).length() > CLOSE
                })
            });
            if beyond {
                return extended(&face.surface);
            }
        }
        face.surface.clone()
    }

    /// Finds out anew for changed faces to which side they look: the wall between two steps looks the other way when the
    /// higher one becomes the lower one.
    fn turn(&mut self) {
        for number in self.changed.clone() {
            let Some(Some(face)) = self.faces.get(number) else { continue };
            if let Some(area) = self.area(face)
                && area.abs() > CLOSE
                && let Some(Some(face)) = self.faces.get_mut(number)
            {
                face.flipped = area < 0.0;
            }
        }
    }

    /// The area on the map of the surface that lies on the left of the borders, seen against the normal. `None` where the
    /// map does not tell it.
    pub fn area(&self, face: &Part) -> Option<f64> {
        let round = match &face.surface {
            Surface::Plane { .. } => false,
            Surface::Cylinder { .. } | Surface::Cone { .. } => true,
            _ => return None,
        };
        let (mut area, mut turns) = (0.0, 0.0);
        for border in &face.loops {
            let mut last: Option<(f64, f64)> = None;
            for side in border {
                let curve = self.edges[side.edge].curve.as_ref()?;
                let count = if matches!(curve.curve, Curve::Line { .. }) { 1 } else { 64 };
                for i in 0..=count {
                    let share = f64::from(i) / f64::from(count);
                    let share = if side.forward { share } else { 1.0 - share };
                    let foot = face.surface.nearest(curve.curve.point(curve.start + (curve.end - curve.start) * share));
                    let mut at = (foot.u, foot.v);
                    if let Some((u, v)) = last {
                        if round {
                            at.0 = angle_near(at.0, u);
                            turns += at.0 - u;
                        }
                        area -= (at.0 - u) * (at.1 + v) * 0.5;
                    }
                    last = Some(at);
                }
            }
            if !round && let (Some((u, v)), Some(first)) = (last, border.first()) {
                // Rounding between the last place and the first one
                let start = face.surface.nearest(self.corners[self.from(*first)]);
                area -= (start.u - u) * (start.v + v) * 0.5;
            }
        }
        (turns.abs() < 0.1).then_some(area)
    }

    /// Puts the sides of a face together into loops again, each beginning where another one ends.
    pub fn chain(&mut self, number: usize) -> Result<()> {
        let sides: Vec<Side> = self.face(number)?.loops.iter().flatten().copied().collect();
        let mut waiting: BTreeMap<usize, Vec<Side>> = BTreeMap::new();
        for side in sides.iter().rev() {
            waiting.entry(self.from(*side)).or_default().push(*side);
        }
        let mut loops = Vec::new();
        for first in sides {
            let own = waiting.get_mut(&self.from(first)).and_then(|all| {
                let at = all.iter().position(|side| *side == first)?;
                Some(all.remove(at))
            });
            let Some(own) = own else { continue };
            let mut border = vec![own];
            while self.to(border[border.len() - 1]) != self.from(first) {
                let at = self.to(border[border.len() - 1]);
                let Some(next) = waiting.get_mut(&at).and_then(Vec::pop) else {
                    return Err(open(number, self.corners[at]));
                };
                border.push(next);
            }
            loops.push(border);
        }
        self.face_mut(number)?.loops = loops;
        Ok(())
    }
}

/// The error for a face whose border does not close.
pub(crate) fn open(face: usize, at: Vec3) -> Error {
    Error::refused(format!("the border of face {face} does not close near {}", place(at)))
}

/// The error for two faces that no longer meet.
pub(crate) fn apart(faces: [usize; 2], at: Vec3) -> Error {
    Error::refused(format!("faces {} and {} do not meet near {}", faces[0], faces[1], place(at)))
}

pub(crate) fn place(p: Vec3) -> String {
    format!("{:.3} {:.3} {:.3}", p.x, p.y, p.z)
}

pub(crate) fn middle(curve: &Segment) -> Vec3 {
    curve.curve.point((curve.start + curve.end) * 0.5)
}

/// The direction in which a curve runs where it is next to a place.
fn run(curve: &Segment, near: Vec3) -> Vec3 {
    curve.curve.derivatives(curve.nearest(near))[1] * (curve.end - curve.start)
}

/// Do two curves run in the same direction where they pass a place?
pub(crate) fn alike(one: &Segment, two: &Segment, near: Vec3) -> bool {
    run(one, near).dot(run(two, near)) >= 0.0
}

/// The same curve between two other places on it, when both are on it. A spline does not go on beyond its ends. A line can
/// run the other way afterwards.
fn stretched(old: &Segment, from: Vec3, to: Vec3, closed: bool) -> Option<Segment> {
    let find = |p: Vec3, near: f64| {
        let t = match &old.curve {
            Curve::Spline(_) => old.nearest(p),
            curve => curve.nearest(p),
        };
        let t = if old.curve.period().is_some() { angle_near(t, near) } else { t };
        ((old.curve.point(t) - p).length() <= CLOSE).then_some(t)
    };
    let (start, mut end) = (find(from, old.start)?, find(to, old.end)?);
    let sweep = old.end - old.start;
    let period = old.curve.period();
    if closed {
        end = start + period?.copysign(sweep);
    }
    let kept = (end - start) * sweep > 0.0;
    if period.is_some_and(|period| !kept || (end - start).abs() > period + 1e-9) {
        return None;
    }
    Some(Segment { curve: old.curve.clone(), start, end })
}

/// A place in the middle of a side.
pub(crate) fn middle_of(parts: &Parts, side: Side) -> Vec3 {
    let edge = &parts.edges[side.edge];
    edge.curve.as_ref().map_or(edge.near, middle)
}
