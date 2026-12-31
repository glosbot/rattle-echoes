// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A ball inside of a body: the faces go inwards by its radius, and its middle goes along the edges and corners that are
//! left there. What it reaches from them is the rounded body.

use super::three::{Kind, Rest};
use super::{missing, on_face};
use crate::chamfer::edges::Sights;
use crate::faces::gap::finish;
use crate::faces::parts::{Part, Parts, Side, middle, place};
use crate::faces::surface::beside;
use crate::faces::tweak::{Change, Changes, Way, tweak};
use body::{Body, Shapes, Topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Fault, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

/// What an edge is to the ball.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    /// Two faces go on into each other.
    Smooth,
    /// Material inside, air around: the ball leaves its surface there.
    Outer,
    /// Air inside: it stays.
    Inner,
}

/// Where the ball rests in a corner.
struct Rests {
    /// For each side that leaves the corner the corner that its face has now.
    corners: BTreeMap<Side, usize>,
}

/// An arc of the ball, from one corner to another.
#[derive(Clone, Copy)]
struct Arc {
    edge: usize,
    from: usize,
}

struct Ball<'a> {
    radius: f64,
    /// The body as it was, with the same numbers as `small`.
    old: &'a Parts,
    small: Parts,
    turns: Vec<Turn>,
}

/// The body with every outer edge and corner as the ball leaves it.
pub(super) fn rolled(shapes: &mut Shapes, body: &Body, topology: &Topology, radius: f64) -> Result<Body> {
    let old = Parts::new(shapes, body, topology)?;
    let turns = turns(shapes, topology)?;
    let small = shrunk(shapes, topology, &old, radius)?;
    let ball = Ball { radius, old: &old, small, turns };
    let mut own = old.clone();
    let mut touched = BTreeSet::new();
    let mut arcs: BTreeMap<(usize, bool), Arc> = BTreeMap::new();
    let mut rests = BTreeMap::new();
    for (corner, ring) in ball.rings()? {
        if let Some(rest) = ball.rest(&mut own, corner, &ring, &mut touched, &mut arcs)? {
            rests.insert(corner, rest);
        }
    }
    for edge in 0..ball.turns.len() {
        if ball.turns[edge] == Turn::Outer {
            ball.tube(&mut own, edge, &rests, &arcs)?;
        }
    }
    ball.tips(&mut own, body, topology)?;
    finish(&mut own, &touched, false)?;
    own.body(shapes)
}

fn turns(shapes: &Shapes, topology: &Topology) -> Result<Vec<Turn>> {
    let mut sights = Sights::new(shapes, topology);
    let mut found = Vec::new();
    for (number, edge) in (0..).zip(&topology.edges) {
        if edge.faces.len() == 2 && edge.faces[0] == edge.faces[1] {
            found.push(Turn::Smooth);
            continue;
        }
        let mut own = BTreeSet::new();
        for share in [0.02, 0.5, 0.98] {
            let sight = sights.at(number, edge.curve.start + (edge.curve.end - edge.curve.start) * share)?;
            own.insert(match (sight.smooth(), sight.outer()) {
                (true, _) => 0,
                (_, true) => 1,
                _ => 2,
            });
        }
        found.push(match own.into_iter().collect::<Vec<i32>>()[..] {
            [0] => Turn::Smooth,
            [1] => Turn::Outer,
            [2] => Turn::Inner,
            _ => return Err(missing("rounding the whole of a body with an edge that loses its angle or turns over")),
        });
    }
    Ok(found)
}

/// The body with all faces moved inwards. Refused where the ball has no room.
fn shrunk(shapes: &Shapes, topology: &Topology, old: &Parts, radius: f64) -> Result<Parts> {
    let small =
        |why: &str| Error::refused(format!("a ball with the radius {radius} does not fit into the body: {why}"));
    let mut changes = Changes::new();
    for number in 0..old.faces.len() {
        let near = old.face(number)?.loops.first().and_then(|border| border.first());
        let near = near.map_or(topology.faces[number].centre, |side| crate::faces::parts::middle_of(old, *side));
        let surface = beside(number, old.face(number)?, near, -radius).map_err(|why| small(&why.text))?;
        changes.insert(number, Change { surface, way: Way::Out(-radius), turned: false });
    }
    let mut parts = old.clone();
    parts.room = parts.room.wider(radius);
    let made = tweak(&parts, &changes).map_err(|why| {
        if why.fault == Fault::Refused {
            // The ball may still have room, on another set of edges
            missing(&format!("rounding the whole of a body whose faces part when they go inwards ({})", why.text))
        } else {
            why
        }
    })?;
    if made.edges.len() != old.edges.len() {
        return Err(missing("rounding the whole of a body with an edge of several free pieces"));
    }
    for (number, face) in made.faces.iter().enumerate() {
        let Some(face) = face else { continue };
        if made.area(face).is_some_and(|area| (area < 0.0) != face.flipped && area.abs() > 1e-6) {
            return Err(small(&format!("face {number} has no place on it for the ball")));
        }
    }
    for (one, two) in made.edges.iter().zip(&old.edges) {
        if let (Some(one), Some(two)) = (&one.curve, &two.curve) {
            let run =
                |curve: &Segment, p: Vec3| curve.curve.derivatives(curve.nearest(p))[1] * (curve.end - curve.start);
            let p = middle(two);
            if one.length() < 1e-5 || run(one, p).dot(run(two, p)) <= 0.0 {
                return Err(small(&format!("an edge ends near {}", place(p))));
            }
        }
    }
    let mut table = shapes.clone();
    let body = made.body(&mut table).map_err(|why| match why.fault {
        Fault::Refused => small(&why.text),
        _ => why,
    })?;
    if body::measure(&table, &body)?.volume >= old.volume {
        return Err(small("nothing is left of it"));
    }
    Ok(made)
}

/// A corner and the sides that leave it, each with its face.
type Ring = (usize, Vec<(Side, usize)>);

impl Ball<'_> {
    /// Around every corner the sides that leave it, each with its face on the left, as they follow each other to the left.
    /// Edges that go all around without a corner are not there.
    fn rings(&self) -> Result<Vec<Ring>> {
        let owners = self.old.owners();
        let mut waiting: BTreeMap<usize, BTreeSet<Side>> = BTreeMap::new();
        for side in owners.keys() {
            waiting.entry(self.old.from(*side)).or_default().insert(*side);
        }
        let mut rings = Vec::new();
        for (corner, mut sides) in waiting {
            if sides.len() == 2 && sides.iter().all(|side| self.old.to(*side) == corner) {
                continue;
            }
            let first = sides.first().copied();
            let mut next = first;
            let mut ring = Vec::new();
            while let Some(side) = next.filter(|side| sides.remove(side)) {
                let (face, l, i) = owners[&side];
                ring.push((side, face));
                let border = &self.old.face(face)?.loops[l];
                next = Some(border[(i + border.len() - 1) % border.len()].back());
            }
            if !sides.is_empty() || next != first {
                return Err(missing(&format!(
                    "rounding the whole of a body that only touches itself in the corner {}",
                    place(self.old.corners[corner])
                )));
            }
            rings.push((corner, ring));
        }
        Ok(rings)
    }

    /// The way out of the body on a face beside the middle of the ball.
    fn out(&self, face: usize, centre: Vec3) -> Result<Vec3> {
        let out = self.small.outwards(face, centre);
        out.ok_or_else(|| missing(&format!("rounding the whole of a body with a corner in the tip of face {face}")))
    }

    fn turn(&self, side: Side) -> Turn {
        self.turns[side.edge]
    }

    /// The new corners and arcs around an old corner, and the part of the ball between them. `None` where nothing changes.
    fn rest(
        &self,
        own: &mut Parts,
        corner: usize,
        ring: &[(Side, usize)],
        touched: &mut BTreeSet<usize>,
        arcs: &mut BTreeMap<(usize, bool), Arc>,
    ) -> Result<Option<Rests>> {
        let Some(begin) = ring.iter().position(|(side, _)| self.turn(*side) == Turn::Outer) else { return Ok(None) };
        let at = || place(self.old.corners[corner]);
        if ring.iter().any(|(side, _)| self.turn(*side) == Turn::Inner) {
            return Err(missing(&format!(
                "rounding the whole of a body where outer and inner edges meet as they do near {}",
                at()
            )));
        }
        let centre = self.small.corners[corner];
        let mut corners = BTreeMap::new();
        // Each outer edge begins another place that the ball touches
        let mut places: Vec<(Side, Vec3, usize)> = Vec::new();
        for k in 0..ring.len() {
            let (side, face) = ring[(begin + k) % ring.len()];
            let out = self.out(face, centre)?;
            if self.turn(side) == Turn::Outer {
                let new = own.corner(centre + out * self.radius);
                places.push((side, out, new));
            } else {
                touched.insert(side.edge);
            }
            let Some((_, first, new)) = places.last() else { continue };
            if (*first - out).length() > 1e-6 {
                return Err(missing(&format!(
                    "rounding the whole of a body with an edge that loses its angle near {}",
                    at()
                )));
            }
            corners.insert(side, *new);
            let edge = &mut own.edges[side.edge];
            if self.turn(side) == Turn::Smooth {
                if side.forward { edge.start = *new } else { edge.end = *new }
            }
        }
        if places.len() < 2 {
            return Err(missing(&format!(
                "rounding the whole of a body with an edge that loses its angle near {}",
                at()
            )));
        }
        // An edge lies between the place before it and its own
        let count = places.len();
        let mut border = Vec::new();
        let mut last: Option<Arc> = None;
        for k in 0..count {
            let (side, out, to) = places[k];
            let (_, before, from) = places[(k + count - 1) % count];
            // Two edges that go on into each other share their arc
            let arc = if let Some(arc) = last.filter(|_| count == 2) {
                arc
            } else {
                let curve = great(centre, self.radius, before, out);
                let curve = curve.ok_or_else(|| {
                    missing(&format!("rounding the whole of a body with an edge like a knife near {}", at()))
                })?;
                let edge = own.edge(from, to, middle(&curve));
                own.edges[edge].curve = Some(curve);
                border.push(Side { edge, forward: true });
                Arc { edge, from }
            };
            last = Some(arc);
            arcs.insert((side.edge, side.forward), arc);
        }
        if count > 2 {
            // Walked as the places follow each other to the left, the ball lies on the left as well
            let frame = Frame { origin: centre, ..Frame::WORLD };
            let surface = Surface::Sphere { frame, radius: self.radius };
            own.faces.push(Some(Part { surface, flipped: false, loops: vec![border] }));
            own.changed.insert(own.faces.len() - 1);
        }
        Ok(Some(Rests { corners }))
    }

    /// The round face along an edge, from one arc to the other.
    fn tube(
        &self,
        own: &mut Parts,
        edge: usize,
        rests: &BTreeMap<usize, Rests>,
        arcs: &BTreeMap<(usize, bool), Arc>,
    ) -> Result<()> {
        let broken = || Error::broken("an edge of the smaller body has no curve");
        let owners = self.old.owners();
        let sides = [true, false].map(|forward| Side { edge, forward });
        let [left, right] = sides.map(|side| owners.get(&side).map(|owner| owner.0));
        let faces = [left.ok_or_else(broken)?, right.ok_or_else(broken)?];
        let spine = self.small.edges[edge].curve.clone().ok_or_else(broken)?;
        let at = |share: f64| -> Option<Rest> {
            let centre = spine.curve.point(spine.start + (spine.end - spine.start) * share);
            let [a, b] = [self.out(faces[0], centre).ok()?, self.out(faces[1], centre).ok()?];
            let out = [a, (a + b).unit()?, b];
            Some(Rest { centre, radius: self.radius, touch: out.map(|out| centre + out * self.radius), out })
        };
        let kind = kind(&spine, &at);
        let closed = self.old.edges[edge].start == self.old.edges[edge].end;
        let pieces = if closed && matches!(kind, Kind::Free) { vec![[0.0, 0.5], [0.5, 1.0]] } else { vec![[0.0, 1.0]] };
        let count = pieces.len();
        // For each cut between pieces the corners on both sides and the arc between them
        let mut cuts: Vec<([usize; 2], Option<Arc>)> = Vec::new();
        for k in 0..=count {
            let [start, end] = [self.old.edges[edge].start, self.old.edges[edge].end];
            let known = if k == 0 { rests.get(&start) } else { rests.get(&end).filter(|_| k == count) };
            if let Some(rest) = known {
                // At the start the edge leaves as the left face walks it, and the right face lies before it; at the end
                // it is the other way round
                let side = sides[usize::from(k != 0)];
                let arc = *arcs.get(&(edge, side.forward)).ok_or_else(broken)?;
                let own_corner = *rest.corners.get(&side).ok_or_else(broken)?;
                let other = if arc.from == own_corner { arc_end(own, arc) } else { arc.from };
                cuts.push((if k == 0 { [own_corner, other] } else { [other, own_corner] }, Some(arc)));
                continue;
            }
            if k == count && closed {
                cuts.push(cuts[0]);
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let ball = at(k as f64 / count as f64).ok_or_else(broken)?;
            let ends = [own.corner(ball.touch[0]), own.corner(ball.touch[2])];
            let arc = if count > 1 {
                let curve = great(ball.centre, self.radius, ball.out[0], ball.out[2]).ok_or_else(broken)?;
                let new = own.edge(ends[0], ends[1], middle(&curve));
                own.edges[new].curve = Some(curve);
                Some(Arc { edge: new, from: ends[0] })
            } else {
                None
            };
            cuts.push((ends, arc));
        }
        let mut ways: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        for (k, [from, to]) in pieces.iter().enumerate() {
            let part = |share: f64| at(from + (to - from) * share);
            let ends = [part(0.0).ok_or_else(broken)?, part(1.0).ok_or_else(broken)?];
            let (surface, lines) = kind.surface([&ends[0], &ends[1]], &mut |share| part(share))?;
            let mut names = [0; 2];
            for (k2, line) in lines.into_iter().enumerate() {
                names[k2] = own.edge(cuts[k].0[k2], cuts[k + 1].0[k2], middle(&line));
                own.edges[names[k2]].curve = Some(line);
                ways[k2].push(names[k2]);
            }
            // The left face walks along the edge, so the round one walks back beside it
            let back = Side { edge: names[0], forward: false };
            let there = Side { edge: names[1], forward: true };
            let loops = match (cuts[k].1, cuts[k + 1].1) {
                (Some(first), Some(last)) => {
                    let first = Side { edge: first.edge, forward: first.from == cuts[k].0[0] };
                    let last = Side { edge: last.edge, forward: last.from == cuts[k + 1].0[1] };
                    vec![vec![back, first, there, last]]
                }
                _ => vec![vec![back], vec![there]],
            };
            let ball = part(0.5).ok_or_else(broken)?;
            let foot = surface.nearest(ball.touch[1]);
            let normal = surface.normal(foot.u, foot.v).ok_or_else(broken)?;
            own.faces.push(Some(Part { surface, flipped: normal.dot(ball.out[1]) < 0.0, loops }));
            own.changed.insert(own.faces.len() - 1);
        }
        for k in 0..2 {
            let border = own.face_mut(faces[k])?.loops.iter_mut().find(|border| border.contains(&sides[k]));
            let border = border.ok_or_else(broken)?;
            let i = border.iter().position(|side| *side == sides[k]).unwrap_or(0);
            let new = ways[k].iter().map(|edge| Side { edge: *edge, forward: sides[k].forward });
            if sides[k].forward {
                border.splice(i..=i, new);
            } else {
                border.splice(i..=i, new.rev());
            }
        }
        Ok(())
    }

    /// The tips of cones, where the ball rests and leaves a cap.
    fn tips(&self, own: &mut Parts, body: &Body, topology: &Topology) -> Result<()> {
        for (number, name) in (0..).zip(0..self.old.faces.len()) {
            let [old, small] = [self.old.face(name)?, self.small.face(name)?];
            let (Some((sharp, ..)), Some((centre, frame, half_angle))) = (tip(&old.surface), tip(&small.surface))
            else {
                continue;
            };
            if old.flipped || !on_face(body, topology, number, sharp) {
                continue;
            }
            if self.old.corners.iter().any(|corner| (*corner - sharp).length() < 1e-6) {
                return Err(missing("rounding the whole of a body with a corner in the tip of a cone"));
            }
            // From the middle of the ball to the tip
            let up = (sharp - centre).unit().ok_or_else(|| Error::broken("a cone that did not move"))?;
            let (high, wide) = (self.radius * half_angle.abs().sin(), self.radius * half_angle.cos());
            let round = Frame { origin: centre + up * high, ..frame };
            let curve = Segment { curve: Curve::Circle { frame: round, radius: wide }, start: 0.0, end: TAU };
            let corner = own.corner(curve.start_point());
            let edge = own.edge(corner, corner, middle(&curve));
            own.edges[edge].curve = Some(curve);
            // Around the way to the tip the cap lies on the left
            let forward = frame.z.dot(up) > 0.0;
            own.face_mut(name)?.loops.push(vec![Side { edge, forward: !forward }]);
            let surface = Surface::Sphere { frame: Frame { origin: centre, ..frame }, radius: self.radius };
            own.faces.push(Some(Part { surface, flipped: false, loops: vec![vec![Side { edge, forward }]] }));
            own.changed.insert(own.faces.len() - 1);
        }
        Ok(())
    }
}

/// The tip of a cone, with its axis and its angle.
fn tip(surface: &Surface) -> Option<(Vec3, Frame, f64)> {
    match surface {
        Surface::Cone { frame, radius, half_angle } => {
            Some((frame.origin - frame.z * (radius / half_angle.tan()), *frame, *half_angle))
        }
        _ => None,
    }
}

/// Has the body the tip of a cone that points outwards? It is no edge, but it is sharp.
pub(super) fn is_pointed(shapes: &Shapes, body: &Body, topology: &Topology) -> bool {
    (0..).zip(&topology.faces).any(|(number, face)| {
        let tip = tip(&shapes.surfaces[face.surface as usize]);
        !face.reversed && tip.is_some_and(|(tip, ..)| on_face(body, topology, number, tip))
    })
}

fn arc_end(own: &Parts, arc: Arc) -> usize {
    let edge = &own.edges[arc.edge];
    if edge.start == arc.from { edge.end } else { edge.start }
}

/// The shorter way over a ball from one direction to another.
fn great(centre: Vec3, radius: f64, from: Vec3, to: Vec3) -> Option<Segment> {
    let across = from.cross(to);
    let frame = Frame::new(centre, across.unit()?, from)?;
    let end = across.length().atan2(from.dot(to));
    (end < 3.1).then_some(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end })
}

/// Along lines and around an axis the round face is known exactly, where the faces beside it look the same all along.
fn kind(spine: &Segment, at: &dyn Fn(f64) -> Option<Rest>) -> Kind {
    let shares = [0.0, 0.2, 0.45, 0.7, 1.0];
    let balls: Option<Vec<Rest>> = shares.iter().map(|share| at(*share)).collect();
    let Some(balls) = balls else { return Kind::Free };
    match &spine.curve {
        Curve::Line { .. }
            if balls.iter().all(|ball| (0..3).all(|k| (ball.out[k] - balls[0].out[k]).length() < 1e-9)) =>
        {
            Kind::Straight
        }
        Curve::Circle { frame, .. } => {
            let seen = |ball: &Rest, k: usize| {
                let local = frame.local(ball.touch[k]);
                (local.x.hypot(local.y), local.z)
            };
            let even = |ball: &Rest| {
                (0..3).all(|k| {
                    let (a, b) = (seen(ball, k), seen(&balls[0], k));
                    (a.0 - b.0).abs() < 1e-8 && (a.1 - b.1).abs() < 1e-8
                })
            };
            if balls.iter().all(even) { Kind::Around(*frame) } else { Kind::Free }
        }
        _ => Kind::Free,
    }
}
