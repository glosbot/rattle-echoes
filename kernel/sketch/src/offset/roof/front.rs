// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The front that moves inwards from all sides of a roof, from one event to the next.

use super::{RoofEdge, RoofNode};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// Places nearer to each other than this, in millimetres, are one.
const SAME: f64 = 1e-7;
/// Stands for a node or a side that is not known yet.
const NONE: usize = usize::MAX;
/// Directions that differ by less than this, in radians, are one.
const PARALLEL: f64 = 1e-9;

/// The directions of the sides, and the ones in which they move.
#[derive(Default)]
pub(super) struct Lines {
    pub ways: Vec<Vec3>,
    pub normals: Vec<Vec3>,
}

/// A corner of the front.
#[derive(Clone, Copy, Debug)]
struct Corner {
    place: Vec3,
    /// The side that ends here and the side that starts here.
    before: usize,
    after: usize,
    /// The node from which it draws its line, and the two sides beside that.
    from: usize,
    drawn: [usize; 2],
}

pub(super) struct Front<'a> {
    lines: &'a Lines,
    nodes: &'a mut Vec<RoofNode>,
    edges: Vec<RoofEdge>,
    loops: Vec<Vec<Corner>>,
    /// How far it has moved.
    moved: f64,
}

impl<'a> Front<'a> {
    /// The sides of each loop, and at the same places the nodes where they start.
    pub fn new(lines: &'a Lines, nodes: &'a mut Vec<RoofNode>, loops: &[Vec<usize>]) -> Front<'a> {
        let corners = |sides: &Vec<usize>| {
            let corner = |i: usize| {
                let (before, after) = (sides[(i + sides.len() - 1) % sides.len()], sides[i]);
                Corner { place: nodes[after].place, before, after, from: after, drawn: [before, after] }
            };
            (0..sides.len()).map(corner).collect()
        };
        let loops = loops.iter().map(corners).collect();
        Front { lines, nodes, edges: Vec::new(), loops, moved: 0.0 }
    }

    /// Moves on until nothing is left.
    pub fn run(mut self) -> Result<Vec<RoofEdge>> {
        // Every event takes away a side of the front, or divides it at a corner that points inwards.
        let most = 10 * self.lines.ways.len() + 100;
        for _ in 0..most {
            if self.loops.is_empty() {
                return Ok(self.edges);
            }
            let step = self.next().ok_or_else(|| Error::broken("a roof has no end"))?;
            self.moved += step;
            for i in 0..self.loops.len() {
                for j in 0..self.loops[i].len() {
                    let speed = self.speed(self.loops[i][j]);
                    self.loops[i][j].place = self.loops[i][j].place + speed * step;
                }
            }
            self.renew();
        }
        Err(Error::broken("a roof takes too many steps"))
    }

    /// Where a corner moves while the front moves by 1.
    fn speed(&self, corner: Corner) -> Vec3 {
        let [one, other] = [self.lines.normals[corner.before], self.lines.normals[corner.after]];
        let across = one.cross(other).z;
        if across.abs() < PARALLEL {
            return one;
        }
        // At a right angle to `one` it moves just so far that it keeps up with `other`.
        let along = Vec3::new(-one.y, one.x, 0.0);
        one + along * ((1.0 - one.dot(other)) / across)
    }

    /// How far the front moves until the next event.
    fn next(&self) -> Option<f64> {
        let mut least = f64::INFINITY;
        for corners in &self.loops {
            for (i, corner) in corners.iter().enumerate() {
                let next = corners[(i + 1) % corners.len()];
                let way = self.lines.ways[corner.after];
                let length = (next.place - corner.place).dot(way);
                let shrinks = (self.speed(*corner) - self.speed(next)).dot(way);
                if shrinks > PARALLEL {
                    least = least.min((length / shrinks).max(0.0));
                }
            }
        }
        let inwards = |c: &&Corner| self.lines.ways[c.before].cross(self.lines.ways[c.after]).z < -PARALLEL;
        for corner in self.loops.iter().flatten().filter(inwards) {
            let speed = self.speed(*corner);
            for corners in &self.loops {
                for (i, start) in corners.iter().enumerate() {
                    let side = start.after;
                    if side == corner.before || side == corner.after {
                        continue;
                    }
                    let end = corners[(i + 1) % corners.len()];
                    let normal = self.lines.normals[side];
                    let height = (corner.place - start.place).dot(normal);
                    let falls = 1.0 - speed.dot(normal);
                    if height <= SAME || falls <= PARALLEL || height / falls >= least {
                        continue;
                    }
                    let step = height / falls;
                    let way = self.lines.ways[side];
                    let at = |place: Vec3, speed: Vec3| (place + speed * step).dot(way);
                    let here = at(corner.place, speed);
                    let is_on = here >= at(start.place, self.speed(*start)) - SAME
                        && here <= at(end.place, self.speed(end)) + SAME;
                    if is_on {
                        least = step;
                    }
                }
            }
        }
        least.is_finite().then_some(least)
    }

    /// Puts the front together anew where parts of it have met.
    fn renew(&mut self) {
        loop {
            let mut changed = self.without_short_sides();
            changed |= self.with_all_corners();
            changed |= self.turned_at_corners();
            changed |= self.without_ridges();
            if !changed {
                break;
            }
        }
        // A corner between a side and itself was only there to divide it.
        for corners in &mut self.loops {
            corners.retain(|corner| corner.before != corner.after);
        }
        self.loops.retain(|corners| !corners.is_empty());
        // Whatever has a new neighbour begins a new line here.
        for i in 0..self.loops.len() {
            for j in 0..self.loops[i].len() {
                let corner = self.loops[i][j];
                if corner.drawn != [corner.before, corner.after] {
                    let from = self.land(corner);
                    let drawn = [corner.before, corner.after];
                    self.loops[i][j] = Corner { from, drawn, ..corner };
                }
            }
        }
    }

    /// The node at a place, new if there is none yet.
    fn node(&mut self, place: Vec3) -> usize {
        let moved = self.moved;
        let is_here =
            |node: &RoofNode| (node.place - place).length() < 2.0 * SAME && (node.distance - moved).abs() < 2.0 * SAME;
        self.nodes.iter().position(is_here).unwrap_or_else(|| {
            self.nodes.push(RoofNode { place, distance: moved });
            self.nodes.len() - 1
        })
    }

    /// Ends the line that a corner draws at its place.
    fn land(&mut self, corner: Corner) -> usize {
        let node = self.node(corner.place);
        self.edge(corner.from, node, corner.drawn);
        node
    }

    fn edge(&mut self, from: usize, to: usize, sides: [usize; 2]) {
        if from != to && sides[0] != sides[1] && from != NONE {
            let edge = RoofEdge { nodes: [from as u32, to as u32], faces: sides.map(|side| side as u32) };
            let is_same = |known: &RoofEdge| {
                let [a, b] = known.nodes;
                (known.nodes == edge.nodes || [b, a] == edge.nodes)
                    && (known.faces == edge.faces || [known.faces[1], known.faces[0]] == edge.faces)
            };
            if !self.edges.iter().any(is_same) {
                self.edges.push(edge);
            }
        }
    }

    /// Takes out sides without a length.
    fn without_short_sides(&mut self) -> bool {
        let mut changed = false;
        for i in 0..self.loops.len() {
            let mut j = 0;
            while j < self.loops[i].len() && self.loops[i].len() > 1 {
                let k = (j + 1) % self.loops[i].len();
                let (one, other) = (self.loops[i][j], self.loops[i][k]);
                if (one.place - other.place).length() >= SAME {
                    j += 1;
                    continue;
                }
                self.land(one);
                let from = self.land(other);
                // What it draws begins here, so nothing is drawn twice.
                self.loops[i][j] = Corner { after: other.after, from, drawn: [NONE; 2], ..one };
                self.loops[i].remove(k);
                j = j.saturating_sub(1);
                changed = true;
            }
            if self.loops[i].len() == 1 {
                let last = self.loops[i][0];
                self.land(last);
                self.loops[i].clear();
                changed = true;
            }
        }
        self.loops.retain(|corners| !corners.is_empty());
        changed
    }

    /// Divides sides on which a corner lies.
    fn with_all_corners(&mut self) -> bool {
        let places: Vec<Vec3> = self.loops.iter().flatten().map(|corner| corner.place).collect();
        let mut changed = false;
        for place in places {
            for i in 0..self.loops.len() {
                let mut j = 0;
                while j < self.loops[i].len() {
                    let (one, other) = (self.loops[i][j], self.loops[i][(j + 1) % self.loops[i].len()]);
                    let (way, length) = (self.lines.ways[one.after], (other.place - one.place).length());
                    let off = place - one.place;
                    let along = off.dot(way);
                    if along > SAME && along < length - SAME && way.cross(off).length() < SAME {
                        let (from, side) = (self.node(place), one.after);
                        let corner = Corner { place, before: side, after: side, from, drawn: [side; 2] };
                        self.loops[i].insert(j + 1, corner);
                        changed = true;
                    }
                    j += 1;
                }
            }
        }
        changed
    }

    /// Where corners lie on each other, every side goes on into the one that borders the same part of the area.
    fn turned_at_corners(&mut self) -> bool {
        let all: Vec<(usize, usize)> =
            (0..self.loops.len()).flat_map(|i| (0..self.loops[i].len()).map(move |j| (i, j))).collect();
        let mut done = vec![false; all.len()];
        // For the corner at each place in the list: the one whose following side now follows.
        let mut follows: Vec<usize> = (0..all.len()).collect();
        let corner = |n: usize| self.loops[all[n].0][all[n].1];
        for n in 0..all.len() {
            if done[n] {
                continue;
            }
            let here: Vec<usize> = (n..all.len())
                .filter(|&m| !done[m] && (corner(m).place - corner(n).place).length() < 2.0 * SAME)
                .collect();
            here.iter().for_each(|&m| done[m] = true);
            if here.len() < 2 {
                continue;
            }
            // From a side that leaves, counter-clockwise through the area, to the first one that arrives.
            let mut free = here.clone();
            let mut leaving: Vec<(usize, f64, usize)> = Vec::new();
            for &out in &here {
                for &into in &here {
                    let (a, b) = (self.lines.ways[corner(out).after], -self.lines.ways[corner(into).before]);
                    let angle = a.cross(b).z.atan2(a.dot(b)).rem_euclid(TAU);
                    leaving.push((out, if angle > TAU - PARALLEL.sqrt() { 0.0 } else { angle }, into));
                }
            }
            leaving.sort_by(|a, b| a.1.total_cmp(&b.1));
            let mut left = here.clone();
            for (out, _, into) in leaving {
                if left.contains(&out) && free.contains(&into) {
                    left.retain(|&m| m != out);
                    free.retain(|&m| m != into);
                    follows[into] = out;
                }
            }
        }
        if follows.iter().enumerate().all(|(n, &m)| n == m) {
            return false;
        }
        // Walks along the sides in their new order.
        let next = |n: usize| {
            let (i, j) = all[n];
            let place = n - j;
            place + (j + 1) % self.loops[i].len()
        };
        let mut loops = Vec::new();
        let mut landed = Vec::new();
        let mut used = vec![false; all.len()];
        for start in 0..all.len() {
            let mut found = Vec::new();
            let mut n = start;
            while !used[n] {
                used[n] = true;
                let out = follows[n];
                let (into, leaves) = (corner(n), corner(out));
                if out == n {
                    found.push(into);
                } else {
                    landed.push(into);
                    found.push(Corner { after: leaves.after, from: NONE, drawn: [NONE; 2], ..into });
                }
                n = next(out);
            }
            if !found.is_empty() {
                loops.push(found);
            }
        }
        for corner in landed {
            self.land(corner);
        }
        for corners in &mut loops {
            for corner in corners.iter_mut().filter(|corner| corner.from == NONE) {
                corner.from = self.node(corner.place);
            }
        }
        self.loops = loops;
        true
    }

    /// Where two sides lie on each other nothing is left between them but a ridge.
    fn without_ridges(&mut self) -> bool {
        let mut changed = false;
        for i in 0..self.loops.len() {
            let mut j = 0;
            while j < self.loops[i].len() {
                let count = self.loops[i].len();
                let tip = self.loops[i][j];
                let (one, other) = (self.lines.ways[tip.before], self.lines.ways[tip.after]);
                let (before, after) = (self.loops[i][(j + count - 1) % count], self.loops[i][(j + 1) % count]);
                let is_ridge = count > 1
                    && one.cross(other).z.abs() < PARALLEL.sqrt()
                    && one.dot(other) < 0.0
                    && (before.place - after.place).length() < 2.0 * SAME;
                if !is_ridge {
                    j += 1;
                    continue;
                }
                let start = self.land(tip);
                self.land(before);
                let end = self.land(after);
                self.edge(start, end, [tip.before, tip.after]);
                changed = true;
                if count == 2 {
                    self.loops[i].clear();
                    break;
                }
                let joined = Corner { after: after.after, from: end, drawn: [NONE; 2], ..before };
                self.loops[i][(j + count - 1) % count] = joined;
                let mut gone = [j, (j + 1) % count];
                gone.sort_unstable();
                self.loops[i].remove(gone[1]);
                self.loops[i].remove(gone[0]);
                j = 0;
            }
        }
        self.loops.retain(|corners| !corners.is_empty());
        changed
    }
}
