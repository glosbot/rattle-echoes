// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces of a body with new borders, where a ball has rolled along them.

use super::super::missing;
use super::Rolled;
use super::ball::Finders;
use super::band::{across as way_across, band};
use super::cap::{Cap, Now};
use super::hollow::{Crease, Onwards};
use super::meeting::Ending;
use super::roll::{Stretch, Touch, Way};
use body::exact::{self, Edge, Face, Loop, Side};
use body::faces::{Kept, body_with};
use body::{Body, Mesh, Shapes, Topology, lines};
use geom::{DISTANCE, Segment, Surface};
use num::{Error, Fault, Result, Vec3};
use std::collections::BTreeMap;

/// Where a line comes to a place, seen from its start. `way` is the direction there on a line that turns back a little
/// behind the place and passes closely beside it again.
fn arrival(mut line: Segment, place: Vec3, way: Option<Vec3>) -> f64 {
    let whole = line.end - line.start;
    let at = line.nearest(place);
    let Some(way) = way else { return at };
    let onwards = |at: f64| line.curve.tangent(at).is_none_or(|along| (along * whole).dot(way) > 0.0);
    let (mut late, mut step) = (at, 1e-9 * whole);
    while !onwards(late) && (late - step - line.start) * whole > 0.0 {
        late -= step;
        step *= 2.0;
    }
    if late == at {
        return at;
    }
    let mut early = late;
    late = at;
    for _ in 0..60 {
        let middle = (early + late) / 2.0;
        if onwards(middle) { early = middle } else { late = middle }
    }
    line.end = early;
    line.nearest(place)
}

/// The body without what the ball could not reach, or with it at inner edges.
pub(super) fn patch(shapes: &mut Shapes, body: &Body, topology: &Topology, rolled: &[Rolled]) -> Result<Body> {
    let whole = exact(shapes, body, topology);
    let before: Vec<Vec<Loop>> = whole.faces.iter().map(|face| face.loops.clone()).collect();
    let mut patch = Patch {
        whole,
        topology,
        pieces: BTreeMap::new(),
        ways: Vec::new(),
        endings: BTreeMap::new(),
        rests: BTreeMap::new(),
        arcs: BTreeMap::new(),
    };
    patch.divide(rolled)?;
    let finders = Finders::default();
    for (number, rolled) in rolled.iter().enumerate() {
        patch.bands(shapes, &finders, (number, rolled))?;
    }
    drop(finders);
    patch.balls(&rolled.iter().map(|rolled| &rolled.ring).collect::<Vec<_>>())?;
    patch.meet(rolled)?;
    let covered = patch.borders(rolled)?;
    patch.check()?;
    // Faces with the same borders as before keep their triangles
    let left = (0..before.len()).filter(|face| !covered.contains(&(*face as u32)));
    let mut faces: Vec<Option<&[u32]>> = left
        .zip(&patch.whole.faces)
        .map(|(old, face)| (face.loops == before[old]).then_some(&topology.faces[old].triangles[..]))
        .collect();
    let lines = lines(shapes, body, topology)?;
    if lines.is_none() {
        faces.clear();
    }
    let kept = Kept { mesh: &body.mesh, lines: &lines.unwrap_or_default(), faces: &faces };
    // The borders may cross where a rounding is too wide for a face. That does not say that there is no other rounding.
    body_with(shapes, &patch.whole, &kept).map_err(|error| match error.fault {
        Fault::Refused => missing(&format!("a rounding with which the faces do not fit together ({})", error.text)),
        _ => error,
    })
}

/// A new border of a face, from corner to corner, with the face on its left.
pub(super) struct NewBorder {
    pub face: u32,
    pub from: u32,
    pub to: u32,
    pub side: Side,
}

/// The way across a rounding from its left border to its right one: an arc, or the faces across at its end.
#[derive(Clone)]
pub(super) struct Across {
    pub corners: [u32; 2],
    pub sides: Vec<Side>,
}

pub(super) struct Patch<'a> {
    pub whole: exact::Body,
    pub topology: &'a Topology,
    /// The pieces of an edge that was divided, from its start to its end.
    pub pieces: BTreeMap<u32, Vec<u32>>,
    pub ways: Vec<NewBorder>,
    /// Where the open chains end, by their number and end.
    pub endings: BTreeMap<(usize, usize), Ending>,
    /// The places that a resting ball touches, by the corner of the body and the face.
    pub rests: BTreeMap<(u32, u32), u32>,
    /// The arcs in which roundings end at a resting ball, by the corner of the body.
    pub arcs: BTreeMap<u32, Vec<Side>>,
}

impl<'b> Patch<'b> {
    pub fn corner(&mut self, place: Vec3) -> u32 {
        self.whole.corners.push(place);
        self.whole.corners.len() as u32 - 1
    }

    pub fn edge(&mut self, curve: Segment, start: u32, end: u32) -> u32 {
        self.whole.edges.push(Edge { curve, start, end });
        self.whole.edges.len() as u32 - 1
    }

    /// Divides the edges at which the ball leaves a face or comes to one, and those that end at a rounding.
    fn divide(&mut self, rolled: &[Rolled]) -> Result<()> {
        let mut cuts: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
        for knot in rolled.iter().flat_map(|rolled| rolled.caps.iter().flatten()).flat_map(|cap| &cap.knots) {
            if let Now::Shorter(at) = knot.now {
                cuts.entry(knot.edge).or_default().push(at);
            }
        }
        for stretch in rolled.iter().flat_map(|rolled| &rolled.stretches) {
            for end in 0..2 {
                for (edge, at) in self.on_edges(stretch, end).into_iter().flatten() {
                    cuts.entry(edge).or_default().push(at);
                }
            }
        }
        for (number, mut cuts) in cuts {
            let Edge { curve, start, end } = self.whole.edges[number as usize].clone();
            let rising = curve.end >= curve.start;
            cuts.sort_by(|a, b| if rising { a.total_cmp(b) } else { b.total_cmp(a) });
            cuts.dedup();
            let (mut from, mut at) = (start, curve.start);
            let mut pieces = Vec::new();
            for cut in cuts.into_iter().chain([curve.end]) {
                let to = if cut == curve.end { end } else { self.corner(curve.curve.point(cut)) };
                pieces.push(self.edge(Segment { curve: curve.curve.clone(), start: at, end: cut }, from, to));
                (from, at) = (to, cut);
            }
            for border in self.whole.faces.iter_mut().flat_map(|face| &mut face.loops) {
                let Loop::Edges(sides) = border else { continue };
                *sides = sides.iter().flat_map(|side| along(*side, number, &pieces)).collect();
            }
            self.pieces.insert(number, pieces);
        }
        Ok(())
    }

    /// The edges on which the ball lies at one end of a stretch, on the left and on the right, each with its parameter.
    fn on_edges(&self, stretch: &Stretch, end: usize) -> [Option<(u32, f64)>; 2] {
        let Some(stop) = stretch.stops[end] else { return [None; 2] };
        [0, 1].map(|side| {
            if side == stop.side {
                return Some((stop.edge, stop.at));
            }
            let Touch::Edge(edge) = stretch.touches[side] else { return None };
            Some((edge, self.topology.edges[edge as usize].curve.nearest(stop.place.touch[side])))
        })
    }

    /// The new faces along one chain, and the new borders beside them.
    fn bands<'a>(&mut self, shapes: &'a Shapes, finders: &Finders<'a>, (chain, rolled): (usize, &Rolled)) -> Result<()>
    where
        'b: 'a,
    {
        let Rolled { ring, stretches, caps } = rolled;
        // The ways across, at the beginning of each stretch and at the end of the last one: as the stretch before sees
        // it, and as the next one does
        let mut across: Vec<[Across; 2]> = Vec::new();
        if let Some([first, _]) = caps {
            let beside = [ring.faces[0][1], ring.faces[0][0]];
            let mut first = self.cap(first, beside)?;
            self.endings.insert((chain, 0), Ending { corners: first.corners, beside });
            first.corners.reverse();
            first.sides = walked_back(first.sides);
            across.push([first.clone(), first]);
        }
        for (number, stretch) in stretches.iter().enumerate() {
            let before = &stretches[(number + stretches.len() - 1) % stretches.len()];
            if let (Some(there), Some(back)) = (&before.creases[1], &stretch.creases[0]) {
                across.push(self.creased([there, back], stretch.touches)?);
                continue;
            }
            let Some(stop) = &stretch.stops[0] else { continue };
            let mut corners = [0; 2];
            for (side, on) in self.on_edges(stretch, 0).into_iter().enumerate() {
                corners[side] = match on {
                    Some((edge, at)) => self.at(edge, at)?,
                    None => self.corner(stop.place.touch[side]),
                };
            }
            let edge = self.edge(way_across(ring, &stop.place)?, corners[0], corners[1]);
            let arc = Across { corners, sides: vec![Side { edge, forward: true }] };
            across.push([arc.clone(), arc]);
        }
        if let Some([_, last]) = caps {
            let beside = ring.faces[ring.faces.len() - 1];
            let last = self.cap(last, beside)?;
            self.endings.insert((chain, 1), Ending { corners: last.corners, beside });
            across.push([last.clone(), last]);
        }
        let way = Way { shapes, topology: self.topology, finders, ring };
        for (number, stretch) in stretches.iter().enumerate() {
            let band = band(&way, stretch)?;
            let mut sides: [Vec<Side>; 2] = [Vec::new(), Vec::new()];
            let ends = across.get(number).map(|from| [&from[1], &across[(number + 1) % across.len()][0]]);
            for side in 0..2 {
                let face = match stretch.touches[side] {
                    Touch::Edge(edge) => {
                        let ends = ends.ok_or_else(|| Error::broken("a ball rolls around an edge without an end"))?;
                        let middle = stretch.places[stretch.places.len() / 2].touch[side];
                        sides[side] = self.between(edge, ends.map(|end| end.corners[side]), middle)?;
                        continue;
                    }
                    Touch::Face(face) => face,
                };
                let mut curve = band.lines[side].clone();
                let [from, to] = match ends {
                    Some(ends) => ends.map(|end| end.corners[side]),
                    None => [self.corner(curve.start_point()); 2],
                };
                // At the end of the chain and at a crease the surface goes on beyond the place where its border ends. Both
                // ends may be at the same crease.
                let whole = band.lines[side].clone();
                let middle = (whole.start + whole.end) / 2.0;
                let corners = [from, to].map(|corner| self.whole.corners[corner as usize]);
                let places = &stretch.places;
                match &stretch.creases[0] {
                    _ if ends.is_none() || stretch.stops[0].is_some() => {}
                    None => curve.start = whole.nearest(corners[0]),
                    Some(crease) => {
                        let back = Segment { start: middle, end: whole.start, ..whole.clone() };
                        let way = places[0].centre - places[1].centre;
                        curve.start = arrival(back, corners[0], (crease.side != side).then_some(way));
                    }
                }
                match &stretch.creases[1] {
                    _ if ends.is_none() || stretch.stops[1].is_some() => {}
                    None => curve.end = whole.nearest(corners[1]),
                    Some(crease) => {
                        let on = Segment { start: middle, end: whole.end, ..whole.clone() };
                        let way = places[places.len() - 1].centre - places[places.len() - 2].centre;
                        curve.end = arrival(on, corners[1], (crease.side != side).then_some(way));
                    }
                }
                let edge = self.edge(curve, from, to);
                sides[side].push(Side { edge, forward: true });
                self.ways.push(match side {
                    0 => NewBorder { face, from, to, side: Side { edge, forward: true } },
                    _ => NewBorder { face, from: to, to: from, side: Side { edge, forward: false } },
                });
            }
            // Seen from outside, the new face lies on the right of its left border.
            let [left, right] = sides;
            let left = walked_back(left);
            let loops = match ends {
                None => vec![Loop::Edges(right), Loop::Edges(left)],
                Some([from, to]) => {
                    let mut around = right;
                    around.extend(walked_back(to.sides.clone()));
                    around.extend(left);
                    around.extend(&from.sides);
                    vec![Loop::Edges(around)]
                }
            };
            self.whole.faces.push(Face {
                name: String::new(),
                color: None,
                surface: band.surface,
                flipped: band.flipped,
                loops,
            });
        }
        Ok(())
    }

    /// The ways across at a crease, as the stretch before it and the one behind it see it: along the crease, and on to the
    /// face with the bend.
    fn creased(&mut self, parts: [&Crease; 2], touches: [Touch; 2]) -> Result<[Across; 2]> {
        let Crease { side, ridge, .. } = parts[0];
        let Touch::Face(face) = touches[*side] else { return Err(Error::broken("a crease at an edge")) };
        let [other, inside] = [ridge.start_point(), ridge.end_point()].map(|place| self.corner(place));
        let ridge = Side { edge: self.edge(ridge.clone(), other, inside), forward: true };
        let mut ground = None;
        let mut across = Vec::new();
        for (part, crease) in parts.into_iter().enumerate() {
            let on = match &crease.onwards {
                Onwards::Touched => None,
                Onwards::Ground(arc) => Some(*ground.get_or_insert_with(|| self.onwards(arc, inside))),
                Onwards::Cut(border) => {
                    let (end, edge) = self.onwards(border, inside);
                    // This border of the face comes before the crease or behind it, with the face on its left
                    let (from, to, forward) = if part == *side { (end, inside, false) } else { (inside, end, true) };
                    self.ways.push(NewBorder { face, from, to, side: Side { edge, forward } });
                    Some((end, edge))
                }
            };
            let last = on.map_or(inside, |(end, _)| end);
            let sides = [ridge].into_iter().chain(on.map(|(_, edge)| Side { edge, forward: true })).collect();
            // The bend is on the right, or on the left
            across.push(match side {
                1 => Across { corners: [other, last], sides },
                _ => Across { corners: [last, other], sides: walked_back(sides) },
            });
        }
        <[Across; 2]>::try_from(across).map_err(|_| Error::broken("a crease has two sides"))
    }

    /// A new edge from a corner on, and the corner at its end.
    fn onwards(&mut self, curve: &Segment, from: u32) -> (u32, u32) {
        let end = self.corner(curve.end_point());
        (end, self.edge(curve.clone(), from, end))
    }

    /// The end of a rounding: the borders that it gives the faces across. `beside` are the faces on the left and on the
    /// right.
    fn cap(&mut self, cap: &Cap, beside: [u32; 2]) -> Result<Across> {
        if let Some(rest) = &cap.rest {
            return self.at_rest(rest, beside, cap.begin.radius);
        }
        let faces: Vec<u32> =
            [beside[0]].into_iter().chain(cap.cuts.iter().map(|(face, _)| *face)).chain([beside[1]]).collect();
        let mut corners = Vec::new();
        for (knot, faces) in cap.knots.iter().zip(faces.windows(2)) {
            corners.push(match &knot.now {
                Now::Shorter(at) => self.at(knot.edge, *at)?,
                Now::Longer(corner, curve) => {
                    let end = self.corner(knot.place);
                    let edge = self.edge(curve.clone(), *corner, end);
                    // The face on the left walks along this edge away from the rounding, the other one towards it.
                    let [away, towards] = [false, true].map(|forward| Side { edge, forward });
                    self.ways.push(NewBorder { face: faces[0], from: end, to: *corner, side: away });
                    self.ways.push(NewBorder { face: faces[1], from: *corner, to: end, side: towards });
                    end
                }
            });
        }
        let mut sides = Vec::new();
        for ((face, curve), ends) in cap.cuts.iter().zip(corners.windows(2)) {
            let edge = self.edge(curve.clone(), ends[0], ends[1]);
            let side = Side { edge, forward: true };
            sides.push(side);
            self.ways.push(NewBorder { face: *face, from: ends[0], to: ends[1], side });
        }
        let (Some(first), Some(last)) = (corners.first(), corners.last()) else {
            return Err(Error::broken("a rounding ends nowhere"));
        };
        Ok(Across { corners: [*first, *last], sides })
    }

    /// The corner at which an edge was divided.
    fn at(&self, edge: u32, at: f64) -> Result<u32> {
        let mut pieces = self.pieces.get(&edge).into_iter().flatten().map(|piece| &self.whole.edges[*piece as usize]);
        let piece = pieces.find(|piece| piece.curve.start == at);
        Ok(piece.ok_or_else(|| Error::broken("a ball stops where no corner is"))?.start)
    }

    /// The way along the pieces of an edge from corner to corner, past a place between them.
    fn between(&self, edge: u32, [from, to]: [u32; 2], past: Vec3) -> Result<Vec<Side>> {
        let known = &self.topology.edges[edge as usize].curve;
        let past = known.nearest(past);
        let forwards = self.pieces.get(&edge).cloned().unwrap_or_default();
        for forward in [true, false] {
            let mut order: Vec<Side> = forwards.iter().map(|&edge| Side { edge, forward }).collect();
            if !forward {
                order.reverse();
            }
            let count = order.len();
            let Some(first) = order.iter().position(|side| self.ends(*side).0 == from) else { continue };
            let mut way = Vec::new();
            for side in order.into_iter().cycle().skip(first).take(count) {
                if way.last().is_some_and(|last| self.ends(*last).1 != self.ends(side).0) {
                    break;
                }
                way.push(side);
                if self.ends(side).1 == to {
                    let holds = |side: &Side| {
                        let curve = &self.whole.edges[side.edge as usize].curve;
                        (curve.start.min(curve.end)..=curve.start.max(curve.end)).contains(&past)
                    };
                    if way.iter().any(holds) {
                        return Ok(way);
                    }
                    break;
                }
            }
        }
        Err(Error::broken("a ball rolls along an edge, but not from corner to corner"))
    }

    /// The corners where a side begins and ends.
    pub fn ends(&self, side: Side) -> (u32, u32) {
        let edge = &self.whole.edges[side.edge as usize];
        if side.forward { (edge.start, edge.end) } else { (edge.end, edge.start) }
    }

    /// Gives the faces beside the rings their new borders. What lies between the old border and the new one goes away,
    /// and so do faces that the ball does not touch at all. The answer is which faces these are.
    fn borders(&mut self, rolled: &[Rolled]) -> Result<Vec<u32>> {
        let mut old: Vec<u32> = rolled.iter().flat_map(|rolled| &rolled.ring.edges).map(|(edge, _)| *edge).collect();
        old.extend(rolled.iter().flat_map(|rolled| rolled.caps.iter().flatten()).flat_map(|cap| &cap.gone));
        // Such an edge may have been divided by the end of another chain
        old.extend(old.clone().iter().filter_map(|edge| self.pieces.get(edge)).flatten());
        let mut covered = Vec::new();
        for face in 0..self.topology.faces.len() as u32 {
            let loops = std::mem::take(&mut self.whole.faces[face as usize].loops);
            let mut ways: Vec<&NewBorder> = self.ways.iter().filter(|way| way.face == face).collect();
            let is_old = |border: &Loop| matches!(border, Loop::Edges(sides) if sides.iter().any(|side| old.contains(&side.edge)));
            if ways.is_empty() {
                if loops.iter().any(is_old) {
                    if loops.len() > 1 {
                        return Err(missing("a rounding that covers a whole face with a hole"));
                    }
                    covered.push(face);
                }
                self.whole.faces[face as usize].loops = loops;
                continue;
            }
            let mut new = Vec::new();
            let mut walked: Vec<u32> = Vec::new();
            while let Some(first) = ways.pop() {
                let (mut border, mut at) = (vec![first.side], first.to);
                while at != first.from {
                    if let Some(next) = ways.iter().position(|way| way.from == at) {
                        let way = ways.swap_remove(next);
                        border.push(way.side);
                        at = way.to;
                        continue;
                    }
                    let sides =
                        loops.iter().flat_map(|border| if let Loop::Edges(sides) = border { &sides[..] } else { &[] });
                    let mut next = sides.filter(|side| self.ends(**side).0 == at && !walked.contains(&side.edge));
                    let side = next.next().filter(|side| !old.contains(&side.edge));
                    let side =
                        side.ok_or_else(|| missing("a rounding whose border does not divide the face beside it"))?;
                    walked.push(side.edge);
                    border.push(*side);
                    at = self.ends(*side).1;
                }
                new.push(Loop::Edges(border));
            }
            for border in loops {
                let Loop::Edges(sides) = &border else {
                    new.push(border);
                    continue;
                };
                if is_old(&border) || sides.iter().any(|side| walked.contains(&side.edge)) {
                    continue;
                }
                if self.hidden(sides, face, rolled)? {
                    return Err(missing("a rounding over a hole in the face beside it"));
                }
                new.push(border);
            }
            self.whole.faces[face as usize].loops = new;
        }
        for face in covered.iter().rev() {
            self.whole.faces.remove(*face as usize);
        }
        Ok(covered)
    }

    /// Does a part of this border lie where the ball passed over the face?
    fn hidden(&self, sides: &[Side], face: u32, rolled: &[Rolled]) -> Result<bool> {
        let points = |curve: &Segment| -> Result<Vec<Vec3>> {
            Ok(curve.facets(DISTANCE, &[])?.into_iter().map(|at| curve.curve.point(at)).collect())
        };
        let border = sides.iter().map(|side| points(&self.whole.edges[side.edge as usize].curve));
        let border = border.collect::<Result<Vec<_>>>()?.concat();
        for Rolled { ring, stretches, .. } in rolled {
            let edges = ring.edges.iter().map(|(edge, _)| &self.topology.edges[*edge as usize].curve);
            let edges = edges.map(|curve| Ok((curve, points(curve)?))).collect::<Result<Vec<_>>>()?;
            for (stretch, side) in stretches.iter().flat_map(|stretch| [(stretch, 0), (stretch, 1)]) {
                if stretch.touches[side] != Touch::Face(face) {
                    continue;
                }
                for p in &border {
                    let far = |place: &&super::ball::Place| (place.touch[side] - *p).length();
                    let Some(place) = stretch.places.iter().min_by(|a, b| far(a).total_cmp(&far(b))) else { continue };
                    let (touch, out) = (place.touch[side], place.out[side]);
                    let inwards = place.touch[1 - side] - touch;
                    let inwards = inwards - out * inwards.dot(out);
                    // The ball passed over what lies between here and the edges. To look for the nearest place of an
                    // edge takes long, so its points come first.
                    let away = far(&place);
                    let behind = |q: Vec3| away < (q - touch).length();
                    if (*p - touch).dot(inwards) > 0.0
                        && edges.iter().all(|(_, points)| points.iter().all(|q| behind(*q)))
                        && edges.iter().all(|(curve, _)| behind(curve.curve.point(curve.nearest(touch))))
                    {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    /// Every edge is walked as often forwards as back.
    fn check(&self) -> Result<()> {
        let mut walks = vec![0i32; self.whole.edges.len()];
        for border in self.whole.faces.iter().flat_map(|face| &face.loops) {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                walks[side.edge as usize] += if side.forward { 1 } else { -1 };
            }
        }
        if self.whole.solid && walks.iter().any(|walks| *walks != 0) {
            return Err(missing("a rounding that covers more than the faces beside its edges"));
        }
        Ok(())
    }
}

/// The same sides the other way round.
fn walked_back(sides: Vec<Side>) -> Vec<Side> {
    sides.into_iter().rev().map(|side| Side { forward: !side.forward, ..side }).collect()
}

/// A side of an edge that was divided is a row of sides.
pub(super) fn along(side: Side, divided: u32, pieces: &[u32]) -> Vec<Side> {
    if side.edge != divided {
        return vec![side];
    }
    let mut sides: Vec<Side> = pieces.iter().map(|&edge| Side { edge, forward: side.forward }).collect();
    if !side.forward {
        sides.reverse();
    }
    sides
}

/// The faces of a body as a file has them. Faces and edges keep their numbers.
fn exact(shapes: &Shapes, body: &Body, topology: &Topology) -> exact::Body {
    let mut whole = exact::Body { solid: body.solid, corners: topology.corners.clone(), ..exact::Body::default() };
    for edge in &topology.edges {
        let [start, end] = edge.corners.unwrap_or_else(|| {
            // A closed curve has a corner where it begins.
            whole.corners.push(edge.curve.start_point());
            [whole.corners.len() as u32 - 1; 2]
        });
        whole.edges.push(Edge { curve: edge.curve.clone(), start, end });
    }
    for face in &topology.faces {
        let surface = shapes.surfaces[face.surface as usize].clone();
        let side = |&(edge, backwards): &(u32, bool)| Side { edge, forward: !backwards };
        let loops = face.loops.iter().map(|border| Loop::Edges(border.edges.iter().map(side).collect()));
        let mut loops: Vec<Loop> = loops.collect();
        if let Some(tip) = tip_inside(&surface, &face.triangles, &body.mesh, &loops, &whole) {
            whole.corners.push(tip);
            loops.push(Loop::Corner(whole.corners.len() as u32 - 1));
        }
        whole.faces.push(Face { name: String::new(), color: None, surface, flipped: face.reversed, loops });
    }
    whole
}

/// The tip of a cone when it lies inside of the face. The edges do not say so.
fn tip_inside(surface: &Surface, triangles: &[u32], mesh: &Mesh, loops: &[Loop], whole: &exact::Body) -> Option<Vec3> {
    let Surface::Cone { frame, radius, half_angle } = surface else { return None };
    let tip = frame.origin - frame.z * (radius / half_angle.tan());
    let near = |p: Vec3| (p - tip).length() < 1e-5;
    let mut corners = triangles.iter().flat_map(|&t| mesh.triangles[t as usize]);
    let inside = corners.any(|corner| near(mesh.points[corner as usize]));
    let mut sides = loops.iter().flat_map(|border| if let Loop::Edges(sides) = border { &sides[..] } else { &[] });
    let on_border = sides.any(|side| {
        let edge = &whole.edges[side.edge as usize];
        [edge.start, edge.end].iter().any(|&corner| near(whole.corners[corner as usize]))
    });
    (inside && !on_border).then_some(tip)
}
