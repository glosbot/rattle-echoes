// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which part of a body looks to the viewer, and the lines around that part: along its edges, and across its round faces
//! where they turn away.

use super::follow::{Rule, Track};
use super::look::Look;
use super::wire::{Piece, Wire, wires};
use super::{SAME, misses};
use crate::measure::Net;
use crate::topology::lines_near;
use crate::{Body, Shapes, Topology};
use geom::{Curve, Segment, Surface, angle_near};
use num::{Error, Result, Vec3, root};
use std::collections::BTreeMap;

/// A face turns to the viewer when the cosine between its normal and the look is at least this. Below it, it lies along
/// the look: 1e-7 mm on 100 mm.
const ALONG: f64 = 1e-9;
/// Places of two faces on their common edge that are this close, in millimetres, are one.
const ONE: f64 = 1e-6;
/// How far along an edge beyond the end of a side of a triangle its turning place is looked for, in millimetres.
const BESIDE: f64 = 0.005;

/// The curves on the round and free faces of a body where a look only touches them: beyond them the face turns away. A
/// face that lies along the look as a whole, like the side of a round bar seen from its end, has none, and neither has a
/// flat face. Sharp edges are not among them: those are in `Topology::edges`.
///
/// Lines on cylinders and cones and circles on balls are exact, and so are the circles of a ring seen along its axis. All
/// others are splines of degree 3 at most 1e-6 mm beside the true curve. Curves that go on over the edge between two faces
/// make one wire.
///
/// `topology` is that of the body, which can be a solid or a surface body. A bend that differs from a facet by less than
/// 0.002 mm can be missed. `broken` when a curve cannot be followed on its surface; the text names the place.
pub fn silhouette(shapes: &Shapes, body: &Body, topology: &Topology, look: Look) -> Result<Vec<Wire>> {
    if body.mesh.triangles.is_empty() {
        return Ok(Vec::new());
    }
    let front = Front::new(shapes, body, topology, look)?;
    let mut pieces = Vec::new();
    for run in front.runs(&front.turning())? {
        let On::Turn(face) = run.on else { continue };
        pieces.extend(front.curves(&run)?.into_iter().map(|curve| Piece {
            curve,
            faces: vec![face],
            others: Vec::new(),
        }));
    }
    Ok(wires(pieces))
}

/// What a line around the front follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum On {
    /// An edge of the topology.
    Edge(u32),
    /// The inside of a face, where it turns away.
    Turn(u32),
}

/// A step from one node to another. The front is on its left, seen from outside.
#[derive(Clone, Copy)]
pub(super) struct Step {
    from: u32,
    to: u32,
    on: On,
    /// The face of the front beside it.
    face: u32,
}

/// Steps that follow one thing.
pub(super) struct Run {
    pub on: On,
    pub face: u32,
    nodes: Vec<u32>,
}

/// A place where a side of a triangle turns away, on the way from its smaller point to its larger one.
#[derive(Clone, Copy)]
struct Turn {
    node: u32,
    share: f64,
}

pub(super) struct Front<'a> {
    pub net: Net<'a>,
    topology: &'a Topology,
    look: Look,
    /// The points of the mesh, then the places where sides turn away.
    nodes: Vec<Vec3>,
    /// The nodes from which on a run begins anew: tips, and whatever has no normal.
    tips: Vec<u32>,
    /// The number of an edge for each side of a triangle on it, by its two points.
    edge_at: BTreeMap<[u32; 2], u32>,
    /// How far each corner of each triangle looks to the viewer. `None` where the surface has no normal.
    facing: Vec<Option<f64>>,
    turns: BTreeMap<([u32; 2], u32), Turn>,
}

impl<'a> Front<'a> {
    pub fn new(shapes: &'a Shapes, body: &'a Body, topology: &'a Topology, look: Look) -> Result<Front<'a>> {
        let look = look.checked()?;
        let foreign = || Error::argument("the topology does not belong to this body");
        let net = Net::new(shapes, body)?;
        let mut nodes = body.mesh.points.clone();
        let mut edge_at = BTreeMap::new();
        // Not bit for bit: on spline surfaces the last digits of an edge depend on what was asked before
        let found = lines_near(&net, topology)?.ok_or_else(foreign)?;
        for ((line, edge), number) in found.iter().zip(&topology.edges).zip(0..) {
            edge_at.extend(line.windows(2).map(|ends| (key(ends[0], ends[1]), number)));
            // The mesh point at a corner lies where the facets put it, up to some thousandths of a millimetre beside the
            // corner where surfaces meet at a small angle. Every edge there has to end in the corner itself.
            if let (Some(_), [first, .., last]) = (edge.corners, line.as_slice()) {
                nodes[*first as usize] = edge.curve.start_point();
                nodes[*last as usize] = edge.curve.end_point();
            }
        }
        let mut front =
            Front { net, topology, look, nodes, tips: Vec::new(), edge_at, facing: Vec::new(), turns: BTreeMap::new() };
        front.look_at_corners();
        front.find_turns()?;
        Ok(front)
    }

    /// The cosine between the way out of a face at a point and the way to the viewer.
    fn faces(&self, face: u32, p: Vec3) -> Option<f64> {
        let ground = self.net.ground(face);
        let foot = ground.nearest(p);
        if is_tip(ground.surface, p) {
            return None;
        }
        let normal = ground.normal(&foot)?;
        let cosine = -normal.dot(self.look.at(p).unit()?);
        Some(if self.topology.faces[face as usize].reversed { -cosine } else { cosine })
    }

    fn look_at_corners(&mut self) {
        let mut known: BTreeMap<(u32, u32), Option<f64>> = BTreeMap::new();
        for (t, corners) in self.net.mesh.triangles.iter().enumerate() {
            let face = self.net.face_of[t];
            for &corner in corners {
                let value =
                    *known.entry((face, corner)).or_insert_with(|| self.faces(face, self.nodes[corner as usize]));
                if value.is_none() {
                    self.tips.push(corner);
                }
                self.facing.push(value);
            }
        }
        self.tips.sort_unstable();
        self.tips.dedup();
    }

    /// Whether the two ends of a side look to the viewer. A tip looks where the line to it looks.
    fn ends(&self, side: u32) -> [bool; 2] {
        let next = if side % 3 == 2 { side - 2 } else { side + 1 };
        let [a, b] = [side, next].map(|corner| self.facing[corner as usize]);
        let [a, b] = [a.or(b), b.or(a)];
        [a, b].map(|value| value.is_some_and(|value| value > ALONG))
    }

    fn find_turns(&mut self) -> Result<()> {
        for side in 0..self.facing.len() as u32 {
            let [first, second] = self.ends(side);
            let (from, to) = (self.net.from(side), self.net.to(side));
            let place = (key(from, to), self.net.face(side));
            if first == second || self.turns.contains_key(&place) {
                continue;
            }
            let turn = self.turn(place)?;
            // The face on the other side of a smooth edge turns away in the same place
            let other = self.net.beyond(side).and_then(|face| self.turns.get(&(place.0, face)).copied());
            let other = other.filter(|other| (self.nodes[other.node as usize] - turn.0).length() <= ONE);
            let turn = other.unwrap_or_else(|| {
                self.nodes.push(turn.0);
                Turn { node: self.nodes.len() as u32 - 1, share: turn.1 }
            });
            self.turns.insert(place, turn);
        }
        Ok(())
    }

    /// Where a side turns away, and which part of the way that is. Exact on an edge.
    fn turn(&self, (ends, face): ([u32; 2], u32)) -> Result<(Vec3, f64)> {
        let [a, b] = ends.map(|end| self.nodes[end as usize]);
        let [first, second] = [a, b].map(|p| self.faces(face, p).unwrap_or(0.0) - ALONG);
        let share = |p: Vec3| ((p - a).dot(b - a) / (b - a).dot(b - a)).clamp(0.0, 1.0);
        let guess = (first / (first - second)).clamp(0.0, 1.0);
        let guess = if guess.is_nan() { 0.5 } else { guess };
        let near = a + (b - a) * guess;
        let Some(&number) = self.edge_at.get(&ends) else { return Ok((near, guess)) };
        let curve = &self.topology.edges[number as usize].curve;
        let [start, end] = stretch(curve, a, b);
        let value = |t: f64| (self.faces(face, curve.curve.point(t)).unwrap_or(0.0), 0.0);
        // A mesh point can lie where the face turns while the edge does so a little before it or after it, as far as the
        // facets are off: then the place is just outside of this side
        let beyond = || {
            let reach = |t: f64| BESIDE.copysign(end - start) / curve.curve.derivatives(t)[1].length();
            root(value, start - reach(start), start).or_else(|| root(value, end, end + reach(end)))
        };
        let t = root(value, start, end).or_else(beyond);
        let p = curve.curve.point(t.unwrap_or_else(|| curve.nearest(near)));
        Ok((p, share(p)))
    }

    /// The steps across the faces, where they turn away.
    pub fn turning(&self) -> Vec<Step> {
        let mut steps = Vec::new();
        for t in 0..self.net.mesh.triangles.len() as u32 {
            let face = self.net.face_of[t as usize];
            let (mut leaves, mut enters) = (None, None);
            for side in 3 * t..3 * t + 3 {
                let ends = key(self.net.from(side), self.net.to(side));
                match self.ends(side) {
                    [true, false] => leaves = self.turns.get(&(ends, face)).map(|turn| turn.node),
                    [false, true] => enters = self.turns.get(&(ends, face)).map(|turn| turn.node),
                    _ => {}
                }
                // Around a tip the face can turn away in the tip itself
                let next = if side % 3 == 2 { side - 2 } else { side + 1 };
                if self.facing[next as usize].is_none() {
                    match (self.ends(side)[1], self.ends(next)[0]) {
                        (true, false) => leaves = Some(self.net.to(side)),
                        (false, true) => enters = Some(self.net.to(side)),
                        _ => {}
                    }
                }
            }
            if let (Some(from), Some(to)) = (leaves, enters) {
                steps.push(Step { from, to, on: On::Turn(face), face });
            }
        }
        steps
    }

    /// The steps along the edges of the body that part the front from the back.
    pub fn along_edges(&self) -> Vec<Step> {
        let mut steps = Vec::new();
        for side in (0..self.facing.len() as u32).filter(|&side| self.net.is_border(side)) {
            let across = self.net.across[side as usize];
            let is_free = self.net.beyond(side).is_none();
            if !is_free && across < side {
                continue;
            }
            let ends = key(self.net.from(side), self.net.to(side));
            let Some(&edge) = self.edge_at.get(&ends) else { continue };
            // Both sides seen on the way from the smaller point to the larger one
            let seen = |side: u32| {
                let [a, b] = self.ends(side);
                let own = if self.net.from(side) == ends[0] { [a, b] } else { [b, a] };
                (own, self.turns.get(&(ends, self.net.face(side))).copied().filter(|_| a != b))
            };
            let one = seen(side);
            let two = if is_free { ([false; 2], None) } else { seen(across) };
            let mut stops: Vec<Turn> = [one.1, two.1].into_iter().flatten().collect();
            stops.sort_by(|a, b| a.share.total_cmp(&b.share));
            stops.dedup_by_key(|turn| turn.node);
            let mut nodes = vec![ends[0]];
            nodes.extend(stops.iter().map(|turn| turn.node));
            nodes.push(ends[1]);
            let is_front = |(own, turn): ([bool; 2], Option<Turn>), at: usize| {
                let behind = turn.is_some_and(|turn| nodes[1..=at].contains(&turn.node));
                own[usize::from(behind)]
            };
            for at in 0..nodes.len() - 1 {
                let front = [is_front(one, at), is_front(two, at)];
                if front[0] == front[1] {
                    continue;
                }
                let own = if front[0] { side } else { across };
                let forwards = self.net.from(own) == ends[0];
                let (from, to) = if forwards { (nodes[at], nodes[at + 1]) } else { (nodes[at + 1], nodes[at]) };
                steps.push(Step { from, to, on: On::Edge(edge), face: self.net.face(own) });
            }
        }
        steps
    }

    /// The steps as runs that follow one thing each, and end where another one begins, or in a tip.
    pub fn runs(&self, steps: &[Step]) -> Result<Vec<Run>> {
        let mut runs = Vec::new();
        for (steps, _) in ways(steps, |_| true) {
            runs.extend(self.divided(&steps));
        }
        Ok(runs)
    }

    /// The closed ways around the front, each as its runs.
    pub fn rounds(&self) -> Result<Vec<Vec<Run>>> {
        let mut steps = self.turning();
        steps.extend(self.along_edges());
        let ways = ways(&steps, |_| true);
        if ways.iter().any(|(_, closed)| !closed) {
            return Err(Error::broken("the line around the visible faces of a body does not close"));
        }
        Ok(ways.into_iter().map(|(steps, _)| self.divided(&steps)).collect())
    }

    fn divided(&self, steps: &[Step]) -> Vec<Run> {
        let count = steps.len();
        let is_closed = steps[0].from == steps[count - 1].to;
        let begins = |i: usize| {
            let before = &steps[(i + count - 1) % count];
            before.on != steps[i].on || self.tips.binary_search(&steps[i].from).is_ok()
        };
        let first = if is_closed { (0..count).find(|&i| begins(i)).unwrap_or(0) } else { 0 };
        let mut runs: Vec<Run> = Vec::new();
        for k in 0..count {
            let i = (first + k) % count;
            let step = &steps[i];
            match runs.last_mut().filter(|_| !begins(i)) {
                Some(run) => run.nodes.push(step.to),
                None => runs.push(Run { on: step.on, face: step.face, nodes: vec![step.from, step.to] }),
            }
        }
        runs
    }

    /// The exact curves of a run.
    pub fn curves(&self, run: &Run) -> Result<Vec<Segment>> {
        let points: Vec<Vec3> = run.nodes.iter().map(|&node| self.nodes[node as usize]).collect();
        let last = points.len() - 1;
        let is_ring = run.nodes[0] == run.nodes[last];
        let face = match run.on {
            On::Edge(number) => return Ok(pieces(&self.topology.edges[number as usize].curve, &points)),
            On::Turn(face) => face,
        };
        let ground = self.net.ground(face);
        let length: f64 = points.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum();
        if length <= SAME {
            return Ok(Vec::new());
        }
        let middle = middle(&points);
        let named = self.look.turns(ground.surface);
        if !named.is_empty() {
            return Ok(on_named(&named, &self.look.knots(ground.surface), &points));
        }
        let track = Track { ground, rule: Rule::Turn(self.look) };
        let found = track.curve(&points, (!is_ring).then_some([points[0], points[last]]));
        found.ok_or_else(|| {
            let Vec3 { x, y, z } = middle;
            Error::broken(format!("the line where a face turns away cannot be followed at ({x:.4}, {y:.4}, {z:.4})"))
        })
    }
}

/// The middle of the longest step of a line: far from its ends, where other curves can be near.
fn middle(points: &[Vec3]) -> Vec3 {
    let length = |pair: &&[Vec3]| (pair[1] - pair[0]).length();
    let longest = points.windows(2).max_by(|a, b| length(a).total_cmp(&length(b)));
    longest.map_or(points[0], |pair| (pair[0] + pair[1]) / 2.0)
}

/// A line through the mesh as pieces of the curves nearest to it. It goes over from one to another only in the `knots`,
/// where these cross; beside a knot the mesh does not tell which one is meant.
fn on_named(named: &[Curve], knots: &[Vec3], points: &[Vec3]) -> Vec<Segment> {
    let whole = |number: usize| Segment { curve: named[number].clone(), start: 0.0, end: 0.0 };
    let nearest = |p: Vec3| {
        let away = |i: &usize| misses(&named[*i], p);
        (0..named.len()).min_by(|a, b| away(a).total_cmp(&away(b))).unwrap_or(0)
    };
    if knots.is_empty() {
        return pieces(&whole(nearest(middle(points))), points);
    }
    // Parts of the line between the knots, each with its curve
    let reach = 2.0 * points.windows(2).map(|pair| (pair[1] - pair[0]).length()).fold(0.0, f64::max);
    let knot = |p: Vec3| knots.iter().copied().find(|knot| (*knot - p).length() <= reach);
    let mut parts: Vec<Vec<Vec3>> = vec![Vec::new()];
    let mut is_at_knot = false;
    for (i, &p) in points.iter().enumerate() {
        let is_end = i == 0 || i + 1 == points.len();
        match knot(p) {
            Some(knot) if !is_end => {
                if !is_at_knot {
                    if let Some(part) = parts.last_mut() {
                        part.push(knot);
                    }
                    parts.push(vec![knot]);
                }
                is_at_knot = true;
            }
            _ => {
                if let Some(part) = parts.last_mut() {
                    part.push(p);
                }
                is_at_knot = false;
            }
        }
    }
    let on_one = |part: &Vec<Vec3>| pieces(&whole(nearest(middle(part))), part);
    parts.iter().filter(|part| part.len() > 1).flat_map(on_one).collect()
}

fn key(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

/// Whether a surface comes to its axis in a point: there it has no normal, whatever rounding says.
fn is_tip(surface: &Surface, p: Vec3) -> bool {
    match surface {
        Surface::Cone { .. } => super::curve::tip(surface).is_some_and(|tip| (tip - p).length() <= ONE),
        Surface::Torus { frame, major, minor } if major <= minor => {
            let local = frame.local(p);
            local.x.hypot(local.y) <= ONE
        }
        _ => false,
    }
}

/// Steps that follow each other, with "it closes". Where several ways meet in one node, any of them may follow.
fn ways(steps: &[Step], may: impl Fn(&Step) -> bool) -> Vec<(Vec<Step>, bool)> {
    let mut leaving: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut coming: BTreeMap<u32, usize> = BTreeMap::new();
    for (i, step) in steps.iter().enumerate().filter(|(_, step)| may(step)) {
        leaving.entry(step.from).or_default().push(i);
        *coming.entry(step.to).or_default() += 1;
    }
    let mut result = Vec::new();
    let open = |i: &usize| {
        let from = steps[*i].from;
        leaving[&from].len() > coming.get(&from).copied().unwrap_or(0)
    };
    let mut begins: Vec<usize> = (0..steps.len()).filter(open).collect();
    begins.extend(0..steps.len());
    let mut left = leaving.clone();
    let mut is_done = vec![false; steps.len()];
    for first in begins {
        if is_done[first] {
            continue;
        }
        let mut own = Vec::new();
        let mut at = Some(first);
        while let Some(i) = at {
            is_done[i] = true;
            own.push(steps[i]);
            let to = steps[i].to;
            if to == steps[first].from {
                break;
            }
            let waiting = left.entry(to).or_default();
            waiting.retain(|&next| !is_done[next]);
            at = waiting.first().copied();
        }
        let closed = own[own.len() - 1].to == own[0].from;
        result.push((own, closed));
    }
    result
}

/// The parameters of a curve at two neighbouring points of its line, on the short way between them.
fn stretch(curve: &Segment, a: Vec3, b: Vec3) -> [f64; 2] {
    let start = curve.curve.nearest(a);
    let end = curve.curve.nearest(b);
    if curve.curve.period().is_some() {
        return [start, angle_near(end, start)];
    }
    match &curve.curve {
        // Over the seam the one that lies on it is at the other end
        Curve::Spline(spline) if spline.is_closed() => {
            let (first, last) = spline.domain();
            if (end - start).abs() <= (last - first) / 2.0 {
                [start, end]
            } else if (start - first).min(last - start) < (end - first).min(last - end) {
                [first + last - start.clamp(first, last), end]
            } else {
                [start, first + last - end.clamp(first, last)]
            }
        }
        _ => [start, end],
    }
}

/// The piece of a curve along a line through the mesh, as many times around as the line goes. Two where it goes over the
/// seam of a closed spline, none without length.
fn pieces(curve: &Segment, points: &[Vec3]) -> Vec<Segment> {
    let mut found = Vec::new();
    let own = &curve.curve;
    let mut start = own.nearest(points[0]);
    let mut at = start;
    for pair in points.windows(2) {
        let [from, to] = stretch(curve, pair[0], pair[1]);
        let step = to - from;
        if own.period().is_none() && (from - at).abs() > 1e-9 * (1.0 + from.abs()) && step != 0.0 {
            // The line has come to the seam
            found.push(Segment { curve: own.clone(), start, end: at });
            start = from;
            at = from;
        }
        at = if own.period().is_some() { angle_near(own.nearest(pair[1]), at) } else { to };
    }
    found.push(Segment { curve: own.clone(), start, end: at });
    found.retain(|piece| (piece.end - piece.start).abs() * own.derivatives(piece.start)[1].length() > SAME);
    found
}
