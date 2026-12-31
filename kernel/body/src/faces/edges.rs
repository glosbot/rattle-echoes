// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The points on the edges of a body. Every edge is divided once, so the faces beside it share its points.

use super::beside::Beside;
use crate::exact::{Body, Face, Loop, Side};
use geom::{Curve, DISTANCE, Segment};
use num::{Error, Result, Vec3};

/// How often the steps of an edge can be halved. After six times they are finer than anything in the drawing.
const HALVINGS: u8 = 6;

/// The points of the corners and edges of a body.
pub(super) struct Edges<'a> {
    body: &'a Body,
    beside: Beside<'a>,
    /// First the corners of the body, then what lies on the edges. Points of an edge that was divided again stay here
    /// unused.
    pub points: Vec<Vec3>,
    /// For each edge the numbers of its points, from its start to its end. A closed one ends with the first again.
    pub of: Vec<Vec<u32>>,
    /// How often the steps of each edge were halved.
    halved: Vec<u8>,
    /// Whether a closed edge has to have a point in its corner, because another edge ends there.
    fixed: Vec<bool>,
    /// Whether another edge has the same two corners.
    twin: Vec<bool>,
}

impl<'a> Edges<'a> {
    /// The places in the middle of the edges of a face, its seams too.
    pub fn middles(&self, face: &Face) -> Vec<Vec3> {
        let sides = face.loops.iter().flat_map(|l| if let Loop::Edges(sides) = l { &sides[..] } else { &[] });
        let middle = |side: &Side| {
            let Segment { curve, start, end } = &self.body.edges[side.edge as usize].curve;
            curve.point((start + end) / 2.0)
        };
        sides.map(middle).collect()
    }

    /// `loops` holds the borders of all faces without their seams. Edges that are in none of them get no points, and
    /// those that have `places` already keep them.
    pub fn new(body: &'a Body, loops: &[Vec<Vec<Side>>], places: &[Option<Vec<Vec3>>]) -> Result<Edges<'a>> {
        let mut used = vec![false; body.edges.len()];
        for side in loops.iter().flatten().flatten() {
            used[side.edge as usize] = true;
        }
        let mut ends_at = vec![0usize; body.corners.len()];
        let mut pairs: Vec<([u32; 2], usize)> = Vec::new();
        for (i, edge) in body.edges.iter().enumerate().filter(|(i, _)| used[*i]) {
            ends_at[edge.start as usize] += 1;
            ends_at[edge.end as usize] += 1;
            pairs.push(([edge.start.min(edge.end), edge.start.max(edge.end)], i));
        }
        pairs.sort_unstable();
        let mut twin = vec![false; body.edges.len()];
        for pair in pairs.windows(2).filter(|pair| pair[0].0 == pair[1].0) {
            twin[pair[0].1] = true;
            twin[pair[1].1] = true;
        }
        let fixed = body.edges.iter().map(|edge| ends_at[edge.start as usize] > 2).collect();
        let count = body.edges.len();
        let beside = Beside::new(body, loops);
        let points = body.corners.iter().enumerate().map(|(i, p)| beside.corner(i, *p)).collect();
        let mut edges =
            Edges { body, beside, points, of: vec![Vec::new(); count], halved: vec![0; count], fixed, twin };
        for (i, _) in used.iter().enumerate().filter(|(_, used)| **used) {
            match &places[i] {
                Some(places) => edges.take(i, places),
                None => edges.divide(i)?,
            }
        }
        Ok(edges)
    }

    /// Gives an edge the points that it had in another body, and its corners the places that they had there.
    fn take(&mut self, number: usize, places: &[Vec3]) {
        let edge = &self.body.edges[number];
        let last = places.len() - 1;
        let mut points = vec![edge.start];
        points.extend(places[1..last].iter().map(|place| self.put(*place)));
        points.push(edge.end);
        (self.points[edge.start as usize], self.points[edge.end as usize]) = (places[0], places[last]);
        self.of[number] = points;
    }

    /// The point of an edge that lies farthest beside the surfaces there, with that distance, and the one that lies
    /// farthest beside its curve, with that one. In millimetres.
    pub fn astray(&self, number: usize) -> [(f64, Vec3); 2] {
        let curve = &self.body.edges[number].curve;
        let mut most = [(0.0, Vec3::ZERO); 2];
        for point in &self.of[number] {
            let p = self.points[*point as usize];
            let moved = (curve.curve.point(curve.nearest(p)) - p).length();
            for (most, off) in most.iter_mut().zip([self.beside.apart(number, p), moved]) {
                if off > most.0 {
                    *most = (off, p);
                }
            }
        }
        most
    }

    /// Halves the steps of the edges in these loops. False when they are as fine as they can be.
    pub fn finer(&mut self, loops: &[Vec<Side>]) -> Result<bool> {
        let mut edges: Vec<usize> = loops.iter().flatten().map(|side| side.edge as usize).collect();
        edges.sort_unstable();
        edges.dedup();
        let mut changed = false;
        for i in edges {
            if self.halved[i] < HALVINGS {
                self.halved[i] += 1;
                self.divide(i)?;
                changed = true;
            }
        }
        Ok(changed)
    }

    /// How often the steps along these loops were halved at least.
    pub fn halved(&self, loops: &[Vec<Side>]) -> u8 {
        loops.iter().flatten().map(|side| self.halved[side.edge as usize]).min().unwrap_or(0)
    }

    fn divide(&mut self, number: usize) -> Result<()> {
        let edge = &self.body.edges[number];
        let closed = edge.start == edge.end;
        let mut at = self.stops(&edge.curve, closed, self.fixed[number])?;
        let straight = matches!(edge.curve.curve, Curve::Line { .. });
        let least = if closed { 4 } else { 1 + usize::from(!straight && self.twin[number]) };
        while at.len() <= least {
            at = halves(&at);
        }
        for _ in 0..self.halved[number] {
            at = halves(&at);
        }
        let mut points = Vec::with_capacity(at.len());
        // A closed edge whose corner nobody needs begins at a regular place, like every circle of the kernel
        let free = closed && !self.fixed[number] && turns(&edge.curve);
        if closed && !self.fixed[number] {
            // `take` may have moved it to another place on the edge
            let corner = edge.start as usize;
            self.points[corner] = self.beside.corner(corner, self.body.corners[corner]);
        }
        points.push(if free { self.put(self.beside.edge(number, edge.curve.curve.point(at[0]))) } else { edge.start });
        for &t in &at[1..at.len() - 1] {
            points.push(self.put(self.beside.edge(number, edge.curve.curve.point(t))));
        }
        points.push(if closed { points[0] } else { edge.end });
        self.of[number] = points;
        Ok(())
    }

    fn put(&mut self, point: Vec3) -> u32 {
        self.points.push(point);
        self.points.len() as u32 - 1
    }

    /// The parameters of the points, from start to end.
    fn stops(&self, curve: &Segment, closed: bool, fixed: bool) -> Result<Vec<f64>> {
        let round = match &curve.curve {
            Curve::Circle { radius, .. } => Some(*radius),
            Curve::Ellipse { major, minor, .. } => Some(major.max(*minor)),
            _ => None,
        };
        if let Some(radius) = round.filter(|radius| !(*radius > 0.0 && *radius < 1e9)) {
            let why = format!("an edge has a radius of {radius} mm");
            return Err(if radius > 0.0 { Error::limit(why) } else { Error::refused(why) });
        }
        if !(closed && fixed && turns(curve)) {
            return curve.facets(DISTANCE, &[]);
        }
        // The list begins at a regular place. It is turned until the corner comes first.
        let all = curve.facets(DISTANCE, &[curve.start])?;
        let turn = curve.end - curve.start;
        let past = |t: f64| ((t - curve.start) / turn).rem_euclid(1.0);
        let mut parts: Vec<f64> = all[1..].iter().map(|t| past(*t)).filter(|t| *t > 1e-9 && *t < 1.0 - 1e-9).collect();
        parts.sort_unstable_by(f64::total_cmp);
        let inner = parts.into_iter().map(|t| curve.start + t * turn);
        Ok([curve.start].into_iter().chain(inner).chain([curve.end]).collect())
    }

    /// How many points these loops have.
    pub fn count(&self, loops: &[Vec<Side>]) -> usize {
        loops.iter().flatten().map(|side| self.of[side.edge as usize].len() - 1).sum()
    }

    /// The points along a loop, each once, and the place on the exact curve between each and the next.
    pub fn along(&self, sides: &[Side]) -> (Vec<u32>, Vec<Vec3>) {
        let (mut points, mut between) = (Vec::new(), Vec::new());
        for side in sides {
            let mut of = self.of[side.edge as usize].clone();
            if !side.forward {
                of.reverse();
            }
            for step in of.windows(2) {
                points.push(step[0]);
                let [a, b] = [step[0], step[1]].map(|i| self.points[i as usize]);
                between.push((a + b) * 0.5);
            }
        }
        (points, between)
    }
}

/// A whole circle or ellipse.
fn turns(curve: &Segment) -> bool {
    curve.curve.period().is_some_and(|period| (curve.end - curve.start).abs() >= period - 1e-9)
}

fn halves(at: &[f64]) -> Vec<f64> {
    let mut result = vec![at[0]];
    for step in at.windows(2) {
        result.extend([(step[0] + step[1]) * 0.5, step[1]]);
    }
    result
}

/// The borders of every face without its seams: where a face meets itself, it goes on. What is left of a loop that
/// runs along a seam are other loops, or nothing.
pub(crate) fn borders(body: &Body) -> Result<Vec<Vec<Vec<Side>>>> {
    body.faces.iter().map(|face| without_seams(&face.loops, body.edges.len())).collect()
}

fn without_seams(loops: &[Loop], count: usize) -> Result<Vec<Vec<Side>>> {
    let (mut sides, mut next): (Vec<Side>, Vec<usize>) = (Vec::new(), Vec::new());
    for border in loops {
        let Loop::Edges(border) = border else { continue };
        let first = sides.len();
        for (i, side) in border.iter().enumerate() {
            if side.edge as usize >= count {
                return Err(Error::broken("a face names an edge that does not exist"));
            }
            sides.push(*side);
            next.push(first + (i + 1) % border.len());
        }
    }
    let mut by_edge: Vec<usize> = (0..sides.len()).collect();
    by_edge.sort_unstable_by_key(|&i| (sides[i].edge, sides[i].forward));
    let mut partner: Vec<Option<usize>> = vec![None; sides.len()];
    for pair in by_edge.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        if sides[a].edge != sides[b].edge {
            continue;
        }
        if sides[a].forward == sides[b].forward || partner[a].is_some() {
            return Err(Error::refused("a face runs twice along an edge in the same direction"));
        }
        (partner[a], partner[b]) = (Some(b), Some(a));
    }
    let mut done = vec![false; sides.len()];
    let mut result = Vec::new();
    for first in 0..sides.len() {
        if done[first] || partner[first].is_some() {
            continue;
        }
        let (mut at, mut border) = (first, Vec::new());
        while !done[at] {
            done[at] = true;
            border.push(sides[at]);
            at = next[at];
            // Over the seam, and on behind it
            while let Some(other) = partner[at] {
                at = next[other];
            }
        }
        result.push(border);
    }
    Ok(result)
}
