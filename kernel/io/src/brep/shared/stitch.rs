// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that come one by one, each with borders of its own: neighbours find each other and become bodies.
//!
//! 1. Ends of borders that lie in one place become one corner.
//! 2. Two curves between the same corners that run beside each other become one edge. Where a corner lies on a curve that
//!    has found no partner, the curve is cut there, and looks again.
//! 3. In what hangs together, the faces are turned until every edge is walked once in each direction. What is closed then
//!    becomes a solid that looks outwards, or the hollow of the one around it.

use super::gather;
use crate::exact::{Body, Color, Edge, Face, Loop, Side};
use crate::step::scene::{Pieces, shells, take};
use body::measure::{Place, Tree};
use body::{Mesh, Shapes, faces};
use geom::{Curve, Segment, Surface};
use num::Vec3;
use std::collections::{BTreeMap, HashMap};
use std::f64::consts::TAU;

/// A face with borders that nobody else has.
#[derive(Clone, Debug)]
pub struct Patch {
    pub name: String,
    pub color: Option<Color>,
    pub surface: Surface,
    /// As in `Face::flipped`.
    pub flipped: bool,
    /// Each walked as `exact` says. Curves that are only a point count as one, and so does a border of nothing else.
    pub borders: Vec<Vec<Segment>>,
}

/// So often curves are cut and compared again.
const ROUNDS: usize = 4;

/// One curve of a border.
struct Piece {
    curve: Segment,
    ends: [u32; 2],
    /// The edge that it is a part of, and whether it runs the same way.
    edge: Option<(u32, bool)>,
}

/// The corners, found by the cell of space that they lie in.
struct Corners {
    limit: f64,
    points: Vec<Vec3>,
    cells: HashMap<[i64; 3], Vec<u32>>,
}

impl Corners {
    fn cell(&self, p: Vec3) -> [i64; 3] {
        [p.x, p.y, p.z].map(|x| (x / (2.0 * self.limit)).floor() as i64)
    }

    fn at(&mut self, p: Vec3) -> u32 {
        let [x, y, z] = self.cell(p);
        for i in 0..27 {
            let cell = [x + i % 3 - 1, y + i / 3 % 3 - 1, z + i / 9 - 1];
            for &corner in self.cells.get(&cell).into_iter().flatten() {
                if (self.points[corner as usize] - p).length() <= self.limit {
                    return corner;
                }
            }
        }
        let number = self.points.len() as u32;
        self.points.push(p);
        self.cells.entry([x, y, z]).or_default().push(number);
        number
    }
}

/// Faces that are sewn to each other and to no others. The bodies that they make get the name.
#[derive(Clone, Debug, Default)]
pub struct Group {
    pub name: String,
    pub patches: Vec<Patch>,
}

/// Bodies that grow out of groups of faces.
#[derive(Default)]
struct Made {
    bodies: Vec<Option<Body>>,
    /// Closed ones: their number in `bodies`, their triangles, and whether the file had them looking inwards.
    closed: Vec<(usize, Mesh, bool)>,
    notes: Vec<String>,
}

/// The bodies that some faces make, and what is unusual about them. Borders are the same when they are no more than
/// `limit` millimetres apart. A face without a neighbour is a surface body of its own.
///
/// `is_one` says that all of them belong together: a closed skin inside another one is then a hollow, whichever way its
/// faces look. Otherwise it is one only when its faces look inwards.
pub fn stitch(groups: Vec<Group>, limit: f64, is_one: bool) -> (Vec<Body>, Vec<String>) {
    let mut made = Made::default();
    for Group { name, patches } in groups {
        let first = made.bodies.len();
        assembled(sewn(patches, limit), &mut made);
        if !name.is_empty() {
            made.bodies[first..].iter_mut().flatten().for_each(|body| body.name.clone_from(&name));
        }
    }
    nested(made, is_one)
}

fn sewn(patches: Vec<Patch>, limit: f64) -> Pieces {
    let mut corners = Corners { limit, points: Vec::new(), cells: HashMap::new() };
    let mut faces: Vec<Face> = Vec::with_capacity(patches.len());
    // For each face its borders as lists of numbers in `pieces`
    let mut borders: Vec<Vec<Vec<usize>>> = Vec::with_capacity(patches.len());
    let mut pieces: Vec<Piece> = Vec::new();
    for patch in patches {
        let (mut loops, mut chains) = (Vec::new(), Vec::new());
        for curves in patch.borders {
            let (mut chain, mut last) = (Vec::new(), None);
            for curve in curves {
                let ends = [corners.at(curve.start_point()), corners.at(curve.end_point())];
                let p = corners.points[ends[0] as usize];
                last = Some(ends[0]);
                if ends[0] == ends[1] && (1..8).all(|i| (part(&curve, f64::from(i) / 8.0) - p).length() <= limit) {
                    continue;
                }
                chain.push(pieces.len());
                pieces.push(Piece { curve, ends, edge: None });
            }
            match (chain.is_empty(), last) {
                (true, Some(corner)) => loops.push(Loop::Corner(corner)),
                (true, None) => {}
                _ => chains.push(chain),
            }
        }
        faces.push(Face {
            name: patch.name,
            color: patch.color,
            surface: patch.surface,
            flipped: patch.flipped,
            loops,
        });
        borders.push(chains);
    }
    let edges = matched(&mut pieces, &mut borders, &corners, limit);
    for (face, chains) in faces.iter_mut().zip(&borders) {
        for chain in chains {
            let side = |&piece: &usize| pieces[piece].edge.map(|(edge, forward)| Side { edge, forward });
            face.loops.push(Loop::Edges(chain.iter().filter_map(side).collect()));
        }
    }
    let count = faces.len();
    Pieces { faces, triangles: vec![Vec::new(); count], areas: vec![0.0; count], edges, corners: corners.points }
}

/// The edges that the pieces share.
fn matched(pieces: &mut Vec<Piece>, borders: &mut [Vec<Vec<usize>>], corners: &Corners, limit: f64) -> Vec<Edge> {
    for round in 0..=ROUNDS {
        let mut by_ends: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
        let mut partner: Vec<Option<(usize, bool)>> = vec![None; pieces.len()];
        let mut shared = vec![false; pieces.len()];
        for i in 0..pieces.len() {
            let [a, b] = pieces[i].ends;
            let others = by_ends.entry([a.min(b), a.max(b)]).or_default();
            let found = others.iter().find_map(|&k| beside(&pieces[k], &pieces[i], limit).map(|same| (k, same)));
            if let Some((k, _)) = found {
                (partner[i], shared[i], shared[k]) = (found, true, true);
            } else {
                others.push(i);
            }
        }
        if round < ROUNDS && cut(pieces, borders, corners, &shared, limit) {
            continue;
        }
        let mut edges = Vec::new();
        for i in 0..pieces.len() {
            pieces[i].edge = match partner[i] {
                Some((k, same)) => pieces[k].edge.map(|(edge, forward)| (edge, forward == same)),
                None => {
                    let [start, end] = pieces[i].ends;
                    edges.push(Edge { curve: pieces[i].curve.clone(), start, end });
                    Some((edges.len() as u32 - 1, true))
                }
            };
        }
        return edges;
    }
    Vec::new()
}

/// Cuts curves without a partner where the corner of another such curve lies on them. False when there is nothing to cut.
fn cut(
    pieces: &mut Vec<Piece>,
    borders: &mut [Vec<Vec<usize>>],
    corners: &Corners,
    shared: &[bool],
    limit: f64,
) -> bool {
    // Corners at the ends of lonely curves, from left to right
    let mut uses: BTreeMap<u32, usize> = BTreeMap::new();
    pieces.iter().flat_map(|piece| piece.ends).for_each(|corner| *uses.entry(corner).or_default() += 1);
    let lonely: Vec<usize> = (0..pieces.len()).filter(|&i| !shared[i]).collect();
    let mut places: Vec<u32> = lonely.iter().flat_map(|&i| pieces[i].ends).collect();
    let at = |corner: u32| corners.points[corner as usize];
    places.sort_by(|&a, &b| at(a).x.total_cmp(&at(b).x).then(a.cmp(&b)));
    places.dedup();
    let mut parts: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut moved = false;
    // A circle that has got another beginning keeps it, so that its partner does not go after it
    let mut taken: Vec<u32> = Vec::new();
    for i in lonely {
        let Piece { curve, ends, .. } = &pieces[i];
        let (curve, ends) = (curve.clone(), *ends);
        let (low, high) = around(&curve, limit);
        let begin = places.partition_point(|&corner| at(corner).x < low.x);
        let near = places[begin..].iter().copied().take_while(|&corner| at(corner).x <= high.x);
        let inside = |p: Vec3| p.y >= low.y && p.y <= high.y && p.z >= low.z && p.z <= high.z;
        let mut stops: Vec<(f64, u32)> = Vec::new();
        for corner in near.filter(|corner| !ends.contains(corner) && inside(at(*corner)) && !taken.contains(corner)) {
            let share = share_of(&curve, at(corner));
            if share > 0.0 && share < 1.0 && (part(&curve, share) - at(corner)).length() <= limit {
                stops.push((share, corner));
            }
        }
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        if stops.is_empty() {
            continue;
        }
        moved = true;
        let place = |share: f64| curve.start + (curve.end - curve.start) * share;
        // A lone circle only begins elsewhere
        if let ([(share, corner)], true, true) =
            (&stops[..], ends[0] == ends[1] && uses[&ends[0]] == 2, curve.curve.period().is_some())
        {
            let start = place(*share);
            pieces[i].curve = Segment { curve: curve.curve.clone(), start, end: start + (curve.end - curve.start) };
            pieces[i].ends = [*corner; 2];
            taken.push(ends[0]);
            continue;
        }
        let mut list = Vec::with_capacity(stops.len() + 1);
        let mut from = (0.0, ends[0]);
        for to in stops.into_iter().chain([(1.0, ends[1])]) {
            let [start, end] = [from.0, to.0].map(|share| if share == 1.0 { curve.end } else { place(share) });
            let piece =
                Piece { curve: Segment { curve: curve.curve.clone(), start, end }, ends: [from.1, to.1], edge: None };
            if list.is_empty() {
                pieces[i] = piece;
                list.push(i);
            } else {
                list.push(pieces.len());
                pieces.push(piece);
            }
            from = to;
        }
        parts.insert(i, list);
    }
    for chain in borders.iter_mut().flatten() {
        *chain = chain.iter().flat_map(|piece| parts.get(piece).cloned().unwrap_or(vec![*piece])).collect();
    }
    moved
}

/// The box around a piece of a curve, and a little more.
fn around(curve: &Segment, limit: f64) -> (Vec3, Vec3) {
    const PLACES: usize = 32;
    let points: Vec<Vec3> = (0..=PLACES).map(|i| part(curve, i as f64 / PLACES as f64)).collect();
    // Between two places a curve bends away by less than their distance
    let step = points.windows(2).map(|two| (two[1] - two[0]).length()).fold(0.0, f64::max);
    let more = if matches!(curve.curve, Curve::Line { .. }) { limit } else { limit + step };
    let more = Vec3::new(more, more, more);
    let (low, high) = points.iter().fold((points[0], points[0]), |(low, high), p| {
        let pick = |f: fn(f64, f64) -> f64, a: Vec3| Vec3::new(f(a.x, p.x), f(a.y, p.y), f(a.z, p.z));
        (pick(f64::min, low), pick(f64::max, high))
    });
    (low - more, high + more)
}

fn part(curve: &Segment, share: f64) -> Vec3 {
    curve.curve.point(curve.start + (curve.end - curve.start) * share)
}

/// Where on a piece of a curve it is nearest to a point, from 0 at its start to 1.
fn share_of(curve: &Segment, p: Vec3) -> f64 {
    let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
    let t = match &curve.curve {
        Curve::Spline(spline) => spline.nearest_between(p, low, high),
        Curve::Line { .. } => curve.curve.nearest(p),
        _ => {
            // Of the turns, the one in the piece, or the nearer end
            let past = (curve.curve.nearest(p) - low).rem_euclid(TAU);
            let over = past - (high - low);
            low + if over > 0.0 && TAU - past < over { 0.0 } else { past }
        }
    };
    ((t - curve.start) / (curve.end - curve.start)).clamp(0.0, 1.0)
}

/// Whether two curves between the same corners are one edge, and then whether they run the same way.
fn beside(a: &Piece, b: &Piece, limit: f64) -> Option<bool> {
    let shares = [0.25, 0.5, 0.75, 0.125, 0.875].map(|share| {
        let p = part(&b.curve, share);
        let own = share_of(&a.curve, p);
        ((part(&a.curve, own) - p).length() <= limit).then_some(own)
    });
    let [Some(one), Some(_), Some(other), Some(_), Some(_)] = shares else { return None };
    if a.ends[0] == a.ends[1] {
        return (one != other).then_some(one < other);
    }
    Some(a.ends == b.ends)
}

/// Bodies from faces that share their edges.
fn assembled(mut all: Pieces, made: &mut Made) {
    let Made { bodies, closed, notes } = made;
    let groups = shells(&all);
    for group in &groups {
        let agrees = agree(&mut all, group);
        let mut body = take(&all, &[group], false, false);
        let name = body.faces.iter().map(|face| &face.name).find(|name| !name.is_empty()).cloned().unwrap_or_default();
        body.shells[0].closed = agrees && gather::balance(&body, &body.shells[0].faces).values().all(|n| *n == 0);
        let is_free = |face: &Face| {
            matches!(face.surface, Surface::Plane { .. } | Surface::Cylinder { .. } | Surface::Cone { .. })
        };
        if !agrees {
            notes.push(format!("{name}: its faces have no common outside, so it stays a surface body"));
        } else if body.shells[0].closed && !body.faces.iter().any(|face| face.loops.is_empty() && is_free(face)) {
            match faces::body(&mut Shapes::default(), &body) {
                Ok(made) => {
                    let inwards = volume(&made.mesh) < 0.0;
                    closed.push((bodies.len(), made.mesh, inwards));
                }
                Err(error) => notes.push(format!("{name}: it is closed, but stays a surface body, because {error}")),
            }
        }
        bodies.push(Some(body));
    }
}

/// Puts hollows into the bodies around them, and turns every body so that its faces look outwards.
fn nested(made: Made, is_one: bool) -> (Vec<Body>, Vec<String>) {
    let Made { mut bodies, closed, notes } = made;
    let trees: Vec<Option<Tree>> = closed.iter().map(|(_, mesh, _)| Tree::new(mesh).ok()).collect();
    let holds = |outer: usize, inner: usize| {
        let Some(tree) = &trees[outer] else { return false };
        let place = |p: &Vec3| match tree.place(*p, 1e-6) {
            Some(Place::Inside) => Some(true),
            Some(Place::Outside) => Some(false),
            _ => None,
        };
        closed[inner].1.points.iter().find_map(place) == Some(true)
    };
    let size = |i: usize| volume(&closed[i].1).abs();
    let mut hollows: Vec<(usize, usize)> = Vec::new();
    for i in 0..closed.len() {
        let around: Vec<usize> = (0..closed.len()).filter(|&k| k != i && holds(k, i)).collect();
        // Inside of a hollow there can be another solid
        let is_hollow =
            if is_one { around.len() % 2 == 1 } else { closed[i].2 && around.iter().any(|&k| !closed[k].2) };
        let outer = around.into_iter().filter(|&k| is_one || !closed[k].2).min_by(|&a, &b| size(a).total_cmp(&size(b)));
        if let (true, Some(outer)) = (is_hollow, outer) {
            hollows.push((i, outer));
        }
    }
    for (i, (number, _, inwards)) in closed.iter().enumerate() {
        let Some(body) = &mut bodies[*number] else { continue };
        body.solid = true;
        if *inwards != hollows.iter().any(|(inner, _)| *inner == i) {
            for face in &mut body.faces {
                face.flipped = !face.flipped;
                face.loops.iter_mut().for_each(gather::turn);
            }
        }
    }
    for (inner, outer) in hollows {
        if let (Some(inner), Some(outer)) = (bodies[closed[inner].0].take(), &mut bodies[closed[outer].0]) {
            add(outer, inner);
        }
    }
    let mut bodies: Vec<Body> = bodies.into_iter().flatten().collect();
    for body in &mut bodies {
        body.gap = gather::gap(body);
        // One color for all is that of the body
        if let Some(color) = body.faces[0].color.clone()
            && body.faces.iter().all(|face| face.color.as_ref() == Some(&color))
        {
            body.color = Some(color);
            body.faces.iter_mut().for_each(|face| face.color = None);
        }
    }
    (bodies, notes)
}

/// Puts the shells of one body into another.
pub fn add(outer: &mut Body, inner: Body) {
    let [faces, edges, corners] = [outer.faces.len(), outer.edges.len(), outer.corners.len()].map(|n| n as u32);
    for mut face in inner.faces {
        for border in &mut face.loops {
            match border {
                Loop::Corner(corner) => *corner += corners,
                Loop::Edges(sides) => sides.iter_mut().for_each(|side| side.edge += edges),
            }
        }
        outer.faces.push(face);
    }
    outer.edges.extend(inner.edges.into_iter().map(|e| Edge { start: e.start + corners, end: e.end + corners, ..e }));
    outer.corners.extend(inner.corners);
    for mut shell in inner.shells {
        shell.faces.iter_mut().for_each(|face| *face += faces);
        outer.shells.push(shell);
    }
}

fn volume(mesh: &Mesh) -> f64 {
    let Some(&base) = mesh.points.first() else { return 0.0 };
    let one = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|corner| mesh.points[corner as usize] - base);
        a.dot(b.cross(c)) / 6.0
    };
    mesh.triangles.iter().map(one).sum()
}

/// Turns faces of a group until neighbours walk their common edges against each other; the smaller part of them is
/// turned. False when that is not possible.
fn agree(all: &mut Pieces, group: &[u32]) -> bool {
    let mut walks: BTreeMap<u32, Vec<(u32, bool)>> = BTreeMap::new();
    for &face in group {
        for border in &all.faces[face as usize].loops {
            let Loop::Edges(sides) = border else { continue };
            sides.iter().for_each(|side| walks.entry(side.edge).or_default().push((face, side.forward)));
        }
    }
    let mut beside: BTreeMap<u32, Vec<(u32, bool)>> = BTreeMap::new();
    let mut agrees = true;
    for walk in walks.values() {
        // With three and more faces at an edge nothing says who is whose neighbour
        let [(a, forward), (b, other)] = walk[..] else { continue };
        if a == b {
            agrees &= forward != other;
            continue;
        }
        beside.entry(a).or_default().push((b, forward != other));
        beside.entry(b).or_default().push((a, forward != other));
    }
    for &first in group {
        if !beside.contains_key(&first) {
            continue;
        }
        let mut turned: BTreeMap<u32, bool> = BTreeMap::from([(first, false)]);
        let mut waiting = vec![first];
        while let Some(face) = waiting.pop() {
            let own = turned[&face];
            for (other, same) in beside.remove(&face).unwrap_or_default() {
                let expected = own == same;
                match turned.get(&other) {
                    None => {
                        turned.insert(other, expected);
                        waiting.push(other);
                    }
                    Some(known) => agrees &= *known == expected,
                }
            }
        }
        let wrong = turned.values().filter(|turned| **turned).count() * 2 <= turned.len();
        for (face, _) in turned.into_iter().filter(|(_, turned)| *turned == wrong) {
            let face = &mut all.faces[face as usize];
            face.flipped = !face.flipped;
            face.loops.iter_mut().for_each(gather::turn);
        }
    }
    agrees
}
