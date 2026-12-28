// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies between outlines that move while they rise: from the outline in its own plane one way up and one way down.

use super::net::{Spot, fill};
use super::ruled::{kinks, wall};
use super::side::{Kind, Side, Stop};
use super::track::{Place, Track, search};
use super::walk::{Last, Order, Walk, Walked};
use crate::extrude::{straight, swept_along};
use crate::moved::store;
use crate::outline::{Outline, SAME};
use area2d::triangulate;
use body::{Body, Border, Mesh, Shapes};
use geom::{Curve, DISTANCE, Frame, Segment, Spline, Surface};
use num::{Error, Matrix, Result, Vec2, Vec3};
use std::sync::Arc;

/// What is raised, and how.
pub(crate) struct Rise<'a> {
    /// The plane in which the outline has its own size.
    pub place: &'a Frame,
    /// How far the outline moves aside for each millimetre along z.
    pub shift: Vec2,
    /// How far it goes against z and along z.
    pub heights: [f64; 2],
    /// For the piece with this number: millimetres outwards for each millimetre on the way down and on the way up.
    pub speeds: &'a dyn Fn(usize) -> [f64; 2],
    /// With ends, or only the walls.
    pub solid: bool,
    /// All may vanish on the way: the body ends in a tip or an edge there. Otherwise that is refused.
    pub closes: bool,
}

/// The sides of an outline and how they follow each other, while some are still cut in two.
#[derive(Clone)]
struct Parts {
    pieces: Vec<(Segment, usize)>,
    /// What follows on the way down and on the way up.
    next: [Vec<Option<usize>>; 2],
    /// The points at the start and at the end.
    nodes: Vec<[usize; 2]>,
    count: usize,
}

impl Parts {
    fn new(outline: &Outline, rise: &Rise) -> Result<Parts> {
        let space = matrix(rise.place);
        let sides = &outline.sides;
        let mut pieces = Vec::with_capacity(sides.len());
        for side in sides {
            let mut piece = side.piece.clone();
            if side.whole() && matches!(piece.curve, Curve::Circle { .. } | Curve::Ellipse { .. }) {
                // It begins at a place where every such circle has a point
                let there = piece.moved(&space).ok_or_else(|| Error::argument("the axes of a sketch do not fit"))?;
                let stops = there.facets(DISTANCE, &[])?;
                (piece.start, piece.end) = (stops[0], stops[stops.len() - 1]);
            }
            pieces.push((piece, side.number));
        }
        // Where borders touch, the area goes on around the corner in its own part. It gets wider there or splits: a
        // part that grows joins the next one at once, so there the borders count.
        let last = |i: usize| sides[i].points[sides[i].points.len() - 1];
        let grows =
            |up: usize| pieces.iter().any(|(_, number)| (rise.speeds)(*number)[up] > 0.0 && rise.heights[up] > 0.0);
        let own = |i: usize| (0..sides.len()).find(|j| sides[*j].points[0] == last(i));
        let along = |i: usize| own(i).map(|_| sides[i].next);
        let next = [0, 1].map(|up| (0..sides.len()).map(|i| if grows(up) { along(i) } else { own(i) }).collect());
        let any = grows(0) || grows(1);
        let mut points: Vec<(u32, Vec2)> = Vec::new();
        let mut node = |point: u32| {
            let at = outline.points[point as usize];
            let known = points.iter().position(|(other, place)| *other == point || any && rise.solid && *place == at);
            known.unwrap_or_else(|| {
                points.push((point, at));
                points.len() - 1
            })
        };
        let nodes = (0..sides.len()).map(|i| [node(sides[i].points[0]), node(last(i))]).collect();
        let count = points.len();
        let mut parts = Parts { pieces, next, nodes, count };
        for i in 0..parts.pieces.len() {
            let mut places = kinks(&parts.pieces[i].0);
            if parts.pieces[i].0.end < parts.pieces[i].0.start {
                places.reverse();
            }
            let mut at = i;
            for t in places {
                parts.cut(at, t);
                at = parts.pieces.len() - 1;
            }
        }
        Ok(parts)
    }

    /// Cuts a piece in two at a parameter of its curve.
    fn cut(&mut self, i: usize, t: f64) {
        let new = self.pieces.len();
        let (piece, number) = self.pieces[i].clone();
        self.pieces[i].0.end = t;
        self.pieces.push((Segment { start: t, ..piece }, number));
        self.nodes.push([self.count, self.nodes[i][1]]);
        self.nodes[i][1] = self.count;
        self.count += 1;
        for next in &mut self.next {
            let after = next[i];
            next.push(after);
            next[i] = Some(new);
        }
    }

    fn sides(&self, rise: &Rise, up: usize) -> Result<Vec<Side>> {
        let side = |(piece, number): &(Segment, usize)| Side::new(piece, (rise.speeds)(*number)[up], *number);
        self.pieces.iter().map(side).collect()
    }

    fn order(&self, up: usize) -> Order {
        Order { next: self.next[up].clone(), nodes: self.nodes.clone(), count: self.count }
    }
}

fn matrix(place: &Frame) -> Matrix {
    Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin }
}

/// The sides of a walk and what it left. None on a side without a height.
type Way = Option<(Vec<Side>, Walked)>;

/// Both walks. A side that folds on the way is cut in two there, and everything begins anew.
fn walks(parts: &mut Parts, rise: &Rise) -> Result<[Way; 2]> {
    'again: for _ in 0..200 {
        let mut result = [None, None];
        for up in 0..2 {
            if rise.heights[up] <= 0.0 {
                continue;
            }
            let sides = parts.sides(rise, up)?;
            match Walk::run(&sides, &parts.order(up), rise.heights[up]) {
                Ok(walked) => result[up] = Some((sides, walked)),
                Err(Stop::Failed(error)) => return Err(error),
                Err(Stop::Fold(side, u)) => {
                    parts.cut(side, u * sides[side].sense);
                    continue 'again;
                }
            }
        }
        return Ok(result);
    }
    Err(Error::refused("a curve of the outline bends too often for this taper"))
}

/// The outline after its sides have moved outwards by `by` millimetres each, exact for lines and arcs and within 1e-8 mm
/// for other curves. None when nothing is left of it.
pub(crate) fn moved_out(outline: &Outline, by: &dyn Fn(usize) -> f64) -> Result<Vec<sketch::Border>> {
    let speeds = |number: usize| [0.0, by(number)];
    let rise = Rise {
        place: &Frame::WORLD,
        shift: Vec2::ZERO,
        heights: [0.0, 1.0],
        speeds: &speeds,
        solid: true,
        closes: true,
    };
    let mut parts = Parts::new(outline, &rise)?;
    let [_, Some((sides, walked))] = walks(&mut parts, &rise)? else { return Ok(Vec::new()) };
    let run = |run: &Vec<Last>| {
        let piece = |last: &Last| Ok((sides[last.side].number as u32, sides[last.side].piece(last.span, 1.0)?));
        run.iter().map(piece).collect::<Result<sketch::Border>>()
    };
    walked.top.iter().map(run).collect()
}

/// The body.
pub(crate) fn lean(shapes: &mut Shapes, outline: &Outline, rise: &Rise) -> Result<Body> {
    let mut parts = Parts::new(outline, rise)?;
    let walks = walks(&mut parts, rise)?;
    for (up, walk) in walks.iter().enumerate() {
        let Some((_, walked)) = walk else { continue };
        if walked.top.is_empty() && !rise.closes && rise.heights[up] - walked.height > SAME {
            return Err(Error::refused(format!(
                "with this taper the walls meet after {} mm, and nothing is left of the outline up to {} mm",
                walked.height, rise.heights[up]
            )));
        }
    }
    let mut result = Err(Error::broken("no facets"));
    for finer in [1.0, 4.0, 16.0, 64.0] {
        let mut trial = shapes.clone();
        result = Net::new(&mut trial, &parts, rise, &walks, outline.distance / finer).and_then(Net::body);
        if let Ok(body) = result {
            *shapes = trial;
            return Ok(body);
        }
    }
    result
}

/// The regular places on a side between two parameters, neither of them included, for facets that stay within a distance
/// also where the side has moved outwards.
fn stops(side: &Side, [low, high]: [f64; 2], place: &Frame, distance: f64, top: f64) -> Result<Vec<f64>> {
    if side.kind == Kind::Line {
        return Ok(Vec::new());
    }
    let place_of = |i: usize| low + (high - low) * i as f64 / 64.0;
    let widest = (0..=64).map(|i| side.stretch(place_of(i), top)).fold(1.0, f64::max);
    let distance = (distance / widest).max(SAME);
    let mut all = Vec::new();
    let space = matrix(place);
    let whole = |start: f64, end: f64| -> Result<Vec<f64>> {
        let piece = Segment { curve: side.curve.clone(), start, end };
        let there = piece.moved(&space).ok_or_else(|| Error::argument("the axes of a sketch do not fit"))?;
        there.facets(distance, &[])
    };
    match (&side.curve, side.period()) {
        (_, Some(period)) => {
            for t in whole(0.0, period)? {
                let first = low + (t * side.sense - low).rem_euclid(period);
                all.extend((0..4).map(|k| first + period * f64::from(k)));
            }
        }
        (Curve::Spline(spline), _) => {
            let (from, to) = spline.domain();
            all.extend(whole(from, to)?.into_iter().map(|t| t * side.sense));
            all.sort_unstable_by(f64::total_cmp);
            // Behind the ends the grid goes on with the steps that it has there
            let count = all.len();
            for (end, step) in [(all[0], all[0] - all[1]), (all[count - 1], all[count - 1] - all[count - 2])] {
                let step = step / 2.0;
                let limit = if step < 0.0 { low } else { high };
                let steps = ((limit - end) / step).max(0.0).ceil().min(10_000.0) as usize;
                all.extend((1..=steps).map(|k| end + step * k as f64));
            }
        }
        _ => {}
    }
    let same = SAME / side.size;
    all.retain(|u| *u > low + same && *u < high - same);
    all.sort_unstable_by(f64::total_cmp);
    all.dedup_by(|b, a| *b - *a < same);
    Ok(all)
}

/// The mesh while it grows.
struct Net<'a> {
    shapes: &'a mut Shapes,
    rise: &'a Rise<'a>,
    mesh: Mesh,
    /// Of each side the regular places.
    stops: Vec<Vec<f64>>,
}

impl<'a> Net<'a> {
    fn new(
        shapes: &'a mut Shapes,
        parts: &Parts,
        rise: &'a Rise<'a>,
        walks: &[Option<(Vec<Side>, Walked)>; 2],
        distance: f64,
    ) -> Result<Net<'a>> {
        let sides = parts.sides(rise, 1)?;
        let count = sides.len();
        // How far along its curve each side goes anywhere
        let mut spans: Vec<[f64; 2]> = sides.iter().map(|side| side.span).collect();
        let mut wider = |side: usize, u: f64| spans[side] = [spans[side][0].min(u), spans[side][1].max(u)];
        for (_, walked) in walks.iter().flatten() {
            for seam in &walked.seams {
                let ends = seam.heights.map(|h| seam.track.at(seam.beside(&sides), h));
                let places = match &seam.track {
                    Track::Moving { places, .. } => &places[..],
                    Track::Still(_) => &[],
                };
                for place in places.iter().filter(|place| place[2] <= seam.heights[1]).chain(&ends) {
                    for (side, u) in [(seam.sides[0], place[0]), (seam.sides[1], place[1])] {
                        side.into_iter().for_each(|side| wider(side, u));
                    }
                }
            }
        }
        let mut grid = Vec::with_capacity(count);
        for (i, span) in spans.iter().enumerate() {
            let mut own = Vec::new();
            let mut least = f64::INFINITY;
            for (sides, walked) in walks.iter().flatten() {
                let found = stops(&sides[i], *span, rise.place, distance, walked.height)?;
                let step = found.len() as f64;
                if own.is_empty() || step > least {
                    (own, least) = (found, step);
                }
            }
            grid.push(own);
        }
        let mut net = Net { shapes, rise, mesh: Mesh::default(), stops: grid };

        // The outline in its own plane
        let mut base = vec![0; parts.count];
        for (i, side) in sides.iter().enumerate() {
            base[parts.nodes[i][0]] = net.point(side.own(side.span[0])[0], 0.0);
            base[parts.nodes[i][1]] = u32::MAX;
        }
        for (i, side) in sides.iter().enumerate() {
            if base[parts.nodes[i][1]] == u32::MAX {
                base[parts.nodes[i][1]] = net.point(side.own(side.span[1])[0], 0.0);
            }
        }
        let mut edges = Vec::with_capacity(count);
        for (i, side) in sides.iter().enumerate() {
            edges.push(net.level(i, side, side.span, 0.0, 0.0, parts.nodes[i].map(|node| base[node])));
        }
        let mut numbers = [vec![0; count], vec![0; count]];
        for up in 0..2 {
            let sign = [-1.0, 1.0][up];
            match &walks[up] {
                Some((sides, walked)) => {
                    let chains: Vec<Vec<Spot>> = edges.clone();
                    numbers[up] = net.raise(sides, walked, chains, &base, &spans, sign)?;
                }
                // The body ends in the plane of the outline
                None if rise.solid => {
                    let mut rings = Vec::new();
                    let mut seen = vec![false; count];
                    for first in 0..count {
                        let (mut at, mut ring) = (first, Vec::new());
                        while !std::mem::replace(&mut seen[at], true) {
                            ring.extend_from_slice(&edges[at][..edges[at].len() - 1]);
                            at = parts.next[up][at].ok_or_else(|| Error::broken("an open outline with an end"))?;
                        }
                        rings.push(ring);
                    }
                    net.cap(rings, 0.0, sign)?;
                }
                None => {}
            }
        }
        if walks.iter().all(Option::is_some) {
            net.belt(&sides, walks, &numbers)?;
        }
        Ok(net)
    }

    /// A new point of the mesh, at a height above the plane of the outline.
    fn point(&mut self, at: Vec2, z: f64) -> u32 {
        let at = at + self.rise.shift * z;
        self.mesh.points.push(self.rise.place.point(Vec3::new(at.x, at.y, z)));
        self.mesh.points.len() as u32 - 1
    }

    /// The points of a side at one height, from its start to its end.
    fn level(&mut self, i: usize, side: &Side, span: [f64; 2], h: f64, z: f64, ends: [u32; 2]) -> Vec<Spot> {
        let same = SAME / (side.size * side.stretch((span[0] + span[1]) / 2.0, h).max(1e-6));
        let inside = |u: &&f64| **u > span[0] + same && **u < span[1] - same;
        let between: Vec<f64> = self.stops[i].iter().filter(inside).copied().collect();
        let mut row = vec![Spot { u: span[0], h, id: ends[0] }];
        for u in between {
            row.push(Spot { u, h, id: self.point(side.at(u, h), z) });
        }
        row.push(Spot { u: span[1], h, id: ends[1] });
        row
    }

    /// The walls of one walk and the end at its top. Returns the numbers of their surfaces.
    fn raise(
        &mut self,
        sides: &[Side],
        walked: &Walked,
        base: Vec<Vec<Spot>>,
        numbers: &[u32],
        spans: &[[f64; 2]],
        sign: f64,
    ) -> Result<Vec<u32>> {
        let mut ids = numbers.to_vec();
        for node in &walked.nodes[numbers.len()..] {
            ids.push(self.point(node.at, node.height * sign));
        }
        let mut chains: Vec<Vec<Vec<Spot>>> = base.into_iter().map(|row| vec![row]).collect();
        for seam in &walked.seams {
            let places = self.seam(sides, seam, sign, &ids);
            let on = |place: usize| -> Vec<Spot> {
                places.iter().map(|(at, id)| Spot { u: at[place], h: at[2], id: *id }).collect()
            };
            if let Some(side) = seam.sides[0] {
                chains[side].push(on(0));
            }
            if let Some(side) = seam.sides[1] {
                chains[side].push(on(1).into_iter().rev().collect());
            }
        }
        for ridge in &walked.ridges {
            let height = walked.nodes[ridge.places[0].0].height;
            let [i, j] = ridge.sides;
            let mut row: Vec<([f64; 2], u32)> = Vec::new();
            for ends in ridge.places.windows(2) {
                let [(from, [u, v]), (to, [last, _])] = [ends[0], ends[1]];
                let mut stops: Vec<f64> = self.stops[i].iter().copied().filter(|s| *s > u && *s < last).collect();
                stops.extend(self.stops[j].iter().map(|s| u + v - s).filter(|s| *s > u && *s < last));
                let same = SAME / sides[i].size;
                stops.sort_unstable_by(f64::total_cmp);
                stops.dedup_by(|b, a| *b - *a < same);
                stops.retain(|s| s - u > same && last - s > same);
                row.push(([u, v], ids[from]));
                for s in stops {
                    let id = self.point(sides[i].at(s, height), height * sign);
                    row.push(([s, u + v - s], id));
                }
                if to == ridge.places[ridge.places.len() - 1].0 {
                    row.push(([last, u + v - last], ids[to]));
                }
            }
            chains[i].push(row.iter().rev().map(|(at, id)| Spot { u: at[0], h: height, id: *id }).collect());
            chains[j].push(row.iter().map(|(at, id)| Spot { u: at[1], h: height, id: *id }).collect());
        }
        let mut tops = Vec::new();
        for run in &walked.top {
            let mut ring = Vec::new();
            for last in run {
                let ends = last.nodes.map(|node| ids[node]);
                let h = walked.height;
                let row = self.level(last.side, &sides[last.side], last.span, h, h * sign, ends);
                chains[last.side].push(row.iter().rev().copied().collect());
                ring.extend_from_slice(&row[..row.len() - 1]);
            }
            tops.push(ring);
        }
        let mut surfaces = Vec::with_capacity(sides.len());
        for (i, (side, own)) in sides.iter().zip(chains).enumerate() {
            let number = self.surface(side, spans[i], walked.height, sign)?;
            surfaces.push(number);
            let mut triangles = fill(own, &self.stops[i], side.size)?;
            if sign < 0.0 {
                triangles.iter_mut().for_each(|t| t.swap(1, 2));
            }
            self.mesh.triangles.extend(triangles);
            self.mesh.surfaces.resize(self.mesh.triangles.len(), number);
        }
        for seam in &walked.seams {
            self.smooth(sides, seam, &surfaces, sign)?;
        }
        if self.rise.solid && !tops.is_empty() {
            self.cap(tops, walked.height * sign, sign)?;
        }
        Ok(surfaces)
    }

    /// The points on the way of a corner: its ends, and wherever it crosses a line of the grid of one of its walls.
    fn seam(&mut self, sides: &[Side], seam: &super::walk::Seam, sign: f64, ids: &[u32]) -> Vec<(Place, u32)> {
        let beside = seam.beside(sides);
        let ends = seam.heights.map(|h| seam.track.at(beside, h));
        let mut row = vec![(ends[0], ids[seam.nodes[0]])];
        if let Track::Moving { places, .. } = &seam.track {
            let mut all: Vec<Place> = places.iter().copied().filter(|place| place[2] < seam.heights[1]).collect();
            if all.is_empty() {
                all.push(ends[0]);
            }
            all.push(ends[1]);
            let spot = |place: &Place| beside[0].at(place[0], place[2]);
            let (first, last) = (spot(&all[0]), spot(&ends[1]));
            for pair in all.windows(2) {
                let mut crossed: Vec<(f64, Place)> = Vec::new();
                for (k, side) in seam.sides.iter().enumerate() {
                    let Some(side) = side else { continue };
                    let (low, high) = (pair[0][k].min(pair[1][k]), pair[0][k].max(pair[1][k]));
                    for stop in self.stops[*side].iter().filter(|stop| low < **stop && **stop < high) {
                        let off = |part: f64| Track::between(beside, [pair[0], pair[1]], part)[k] - stop;
                        let part = search(off, 0.0, 1.0);
                        let mut place = Track::between(beside, [pair[0], pair[1]], part);
                        place[k] = *stop;
                        crossed.push((part, place));
                    }
                }
                // A stop can be the last place of one step and the first of the next one
                if pair[1] != ends[1] {
                    let on = |k: usize| {
                        seam.sides[k]
                            .is_some_and(|side| self.stops[side].binary_search_by(|s| s.total_cmp(&pair[1][k])).is_ok())
                    };
                    if on(0) || on(1) {
                        crossed.push((1.0, pair[1]));
                    }
                }
                crossed.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (_, place) in crossed {
                    let at = spot(&place);
                    let before = row[row.len() - 1].0;
                    let far = |other: Vec2, h: f64| (at - other).length().max((place[2] - h).abs());
                    let near = far(spot(&before), before[2]) < SAME;
                    let ends = far(first, all[0][2]) < SAME || far(last, seam.heights[1]) < SAME;
                    if near || ends {
                        continue;
                    }
                    let id = self.point(at, place[2] * sign);
                    row.push((place, id));
                }
            }
        }
        row.push((ends[1], ids[seam.nodes[1]]));
        row
    }

    fn cap(&mut self, rings: Vec<Vec<Spot>>, z: f64, sign: f64) -> Result<()> {
        let place = Frame { origin: self.rise.place.point(Vec3::new(0.0, 0.0, z)), ..*self.rise.place };
        let mut points = Vec::new();
        let mut ids = Vec::new();
        let mut loops = Vec::new();
        for ring in rings.iter().filter(|ring| !ring.is_empty()) {
            let first = points.len() as u32;
            for spot in ring {
                let p = place.local(self.mesh.points[spot.id as usize]);
                points.push(Vec2::new(p.x, p.y));
                ids.push(spot.id);
            }
            loops.push((first..points.len() as u32).collect());
        }
        let filled = triangulate(&points, &loops)?;
        if filled.fault > SAME {
            return Err(Error::refused(format!("the outline at the end crosses itself by {} mm", filled.fault)));
        }
        let number = self.shapes.number(Surface::Plane { frame: place });
        for t in filled.triangles {
            let [a, b, c] = t.map(|i| ids[i as usize]);
            self.mesh.triangles.push(if sign > 0.0 { [a, b, c] } else { [c, b, a] });
        }
        self.mesh.surfaces.resize(self.mesh.triangles.len(), number);
        Ok(())
    }

    fn surface(&mut self, side: &Side, span: [f64; 2], height: f64, sign: f64) -> Result<u32> {
        let place = self.rise.place;
        let shift = self.rise.shift * sign;
        let upright = shift == Vec2::ZERO;
        let surface = match &side.curve {
            Curve::Line { .. } => {
                let ([p, _, _], along, out) = (side.own(side.span[0]), side.direction(0.0), side.out(0.0));
                let rise = out * side.speed + shift;
                let up = Vec3::new(rise.x, rise.y, sign);
                let along = Vec3::new(along.x, along.y, 0.0);
                // To the right of the way along the side, whichever way it rises
                let normal = place.vector(along.cross(up) * sign);
                let frame = Frame::new(place.point(Vec3::new(p.x, p.y, 0.0)), normal, place.vector(along));
                Surface::Plane { frame: frame.ok_or_else(|| Error::refused("a line of the outline has no direction"))? }
            }
            _ if side.speed == 0.0 => {
                let way = Vec3::new(shift.x * height, shift.y * height, sign * height);
                let [start, end] = span.map(|u| u * side.sense);
                swept_along(place, &Segment { curve: side.curve.clone(), start, end }, way)?
            }
            Curve::Circle { frame, radius } if upright => {
                let half_angle = side.speed.atan() * side.turn() * sign;
                let frame = Frame { origin: place.point(frame.origin), ..*place };
                Surface::Cone { frame, radius: *radius, half_angle }
            }
            _ => wall(side, span, height, place, shift, sign)?,
        };
        Ok(self.shapes.number(surface))
    }

    /// Where two walls pass smoothly into each other, nobody can find the edge between them afterwards.
    fn smooth(&mut self, sides: &[Side], seam: &super::walk::Seam, surfaces: &[u32], sign: f64) -> Result<()> {
        let [Some(i), Some(j)] = seam.sides else { return Ok(()) };
        let (a, b) = (surfaces[i], surfaces[j]);
        let beside = [&sides[i], &sides[j]];
        let ends = seam.heights.map(|h| seam.track.at(beside, h));
        let [one, two] = [beside[0].direction(ends[0][0]), beside[1].direction(ends[0][1])];
        let is_smooth = one.dot(two) > 0.0 && one.cross(two).abs() < 1f64.to_radians().sin();
        if a == b || !is_smooth || seam.heights[1] - seam.heights[0] < SAME {
            return Ok(());
        }
        let space = |place: Place| {
            let at = beside[0].at(place[0], place[2]) + self.rise.shift * (place[2] * sign);
            self.rise.place.point(Vec3::new(at.x, at.y, place[2] * sign))
        };
        let flat = beside.iter().all(|side| side.kind == Kind::Line);
        let curve = if flat || matches!(seam.track, Track::Still(_)) {
            straight(ends.map(space))?
        } else {
            let height = |k: i32| seam.heights[0] + (seam.heights[1] - seam.heights[0]) * f64::from(k) / 64.0;
            let points: Vec<Vec3> = (0..=64).map(|k| space(seam.track.at(beside, height(k)))).collect();
            let spline = Spline::through(&points, None, None).map_err(Error::refused)?;
            let (start, end) = spline.domain();
            Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
        };
        store(self.shapes, Border { surfaces: [a.min(b), a.max(b)], curve });
        Ok(())
    }

    /// The edges in the plane of the outline between the walls below and above, where these hardly bend.
    fn belt(
        &mut self,
        sides: &[Side],
        walks: &[Option<(Vec<Side>, Walked)>; 2],
        numbers: &[Vec<u32>; 2],
    ) -> Result<()> {
        let [Some((below, _)), Some((above, _))] = walks else { return Ok(()) };
        for (i, side) in sides.iter().enumerate() {
            let (a, b) = (numbers[0][i], numbers[1][i]);
            let bend = below[i].speed.atan() + above[i].speed.atan();
            if a == b || side.kind == Kind::Line || bend.abs() >= 1f64.to_radians() {
                continue;
            }
            let piece = Segment { curve: side.curve.clone(), start: side.span[0], end: side.span[1] };
            let [start, end] = side.span.map(|u| u * side.sense);
            let curve = Segment { start, end, ..piece }.moved(&matrix(self.rise.place));
            let curve = curve.ok_or_else(|| Error::argument("the axes of a sketch do not fit"))?;
            store(self.shapes, Border { surfaces: [a.min(b), a.max(b)], curve });
        }
        Ok(())
    }

    fn body(self) -> Result<Body> {
        let mut mesh = self.mesh;
        // Points of the outline that no wall needs
        let mut used = vec![false; mesh.points.len()];
        mesh.triangles.iter().flatten().for_each(|i| used[*i as usize] = true);
        let mut new = vec![0; used.len()];
        let mut points = Vec::with_capacity(used.len());
        for (i, p) in mesh.points.iter().enumerate().filter(|(i, _)| used[*i]) {
            new[i] = points.len() as u32;
            points.push(*p);
        }
        mesh.points = points;
        mesh.triangles.iter_mut().flatten().for_each(|i| *i = new[*i as usize]);
        if self.rise.solid {
            mesh.check().map_err(|why| Error::broken(format!("extrude with a taper: {why}")))?;
        }
        Ok(Body { mesh, solid: self.rise.solid })
    }
}

impl super::walk::Seam {
    /// The sides for its track; at the end of an open outline twice the same.
    fn beside<'s>(&self, sides: &'s [Side]) -> [&'s Side; 2] {
        let one = self.sides[0].or(self.sides[1]).unwrap_or(0);
        self.sides.map(|side| &sides[side.unwrap_or(one)])
    }
}
