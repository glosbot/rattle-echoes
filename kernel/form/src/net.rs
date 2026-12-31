// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One step of refinement after another: every face with n corners becomes n faces with four.
//!
//! A `Net` can also be a part cut out of a larger one. It knows of each edge and each point whether all faces around it
//! are there. Those that miss one have no place after the next step (NaN), and nothing may ask for them.
//!
//! The rules, for a point P with n faces, whose edges end in E and whose faces have the middles F:
//! - the middle of a face; the middle of an edge and of the two middles beside it, (A + B + F1 + F2) / 4;
//! - a smooth point: ((n - 2) P + sum E / n + sum F / n) / n;
//! - sharp edges: (A + B) / 2; a point at two of them: (6 P + A + B) / 8; at more of them: P;
//! - an edge with a sharpness between 0 and 1 lies between both rules, and so does a point; each step takes 1 away.

use crate::cage::{Cage, edge};
use num::Vec3;
use std::collections::BTreeMap;

/// No face, at the rim.
pub(crate) const NONE: u32 = u32::MAX;

/// An edge between two points.
#[derive(Clone, Debug)]
pub(crate) struct Edge {
    pub ends: [u32; 2],
    /// `NONE` where there is none.
    pub faces: [u32; 2],
    /// 0 is smooth; a rim is always sharp.
    pub sharp: f64,
    /// All its faces are here.
    pub whole: bool,
}

/// What is known of a point besides its place.
#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub sharp: f64,
    /// All faces around it are here.
    pub whole: bool,
}

/// From where in the first net a face comes: from which face, and which of its 2^level by 2^level pieces it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tag {
    pub root: u32,
    pub at: [u32; 2],
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Net {
    pub points: Vec<Vec3>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// The corners of all faces, one face after the other; `starts` says where each begins, and where the last ends.
    corners: Vec<u32>,
    starts: Vec<u32>,
    /// The edge from each of the corners to the next.
    sides: Vec<u32>,
    /// The edges and the faces at each point, in no order.
    around: Vec<Vec<u32>>,
    faces_at: Vec<Vec<u32>>,
    pub tags: Vec<Tag>,
}

/// By which rule a point moves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Rule {
    Smooth,
    /// Along two sharp edges, which end in these points.
    Crease([u32; 2]),
    Corner,
}

impl Net {
    pub fn new(cage: &Cage) -> Net {
        let mut net = Net { points: cage.points.clone(), starts: vec![0], ..Net::default() };
        for (number, face) in cage.faces.iter().enumerate() {
            net.corners.extend(face);
            net.starts.push(net.corners.len() as u32);
            net.tags.push(Tag { root: number as u32, at: [0; 2] });
        }
        let corner = |i: usize| cage.corners.get(&(i as u32)).copied().unwrap_or(0.0);
        net.nodes = (0..net.points.len()).map(|i| Node { sharp: corner(i), whole: true }).collect();
        let mut known = BTreeMap::new();
        for face in 0..net.count() {
            let own = net.face(face).to_vec();
            for i in 0..own.len() {
                let ends = edge(own[i], own[(i + 1) % own.len()]);
                let sharp = cage.creases.get(&ends).copied().unwrap_or(0.0);
                let number = *known.entry(ends).or_insert_with(|| {
                    net.edges.push(Edge { ends, faces: [NONE; 2], sharp, whole: true });
                    net.edges.len() - 1
                });
                let faces = &mut net.edges[number].faces;
                faces[usize::from(faces[0] != NONE)] = face;
                net.sides.push(number as u32);
            }
        }
        for edge in &mut net.edges {
            if edge.faces[1] == NONE {
                edge.sharp = f64::INFINITY;
            }
        }
        net.index();
        net
    }

    fn index(&mut self) {
        self.around = vec![Vec::new(); self.points.len()];
        self.faces_at = vec![Vec::new(); self.points.len()];
        for (number, edge) in self.edges.iter().enumerate() {
            edge.ends.iter().for_each(|i| self.around[*i as usize].push(number as u32));
        }
        for face in 0..self.count() {
            let (from, to) = (self.starts[face as usize] as usize, self.starts[face as usize + 1] as usize);
            for i in from..to {
                self.faces_at[self.corners[i] as usize].push(face);
            }
        }
    }

    /// How many faces there are.
    pub fn count(&self) -> u32 {
        self.starts.len() as u32 - 1
    }

    pub fn face(&self, face: u32) -> &[u32] {
        &self.corners[self.starts[face as usize] as usize..self.starts[face as usize + 1] as usize]
    }

    /// The edges of a face, each from the corner with the same number to the next.
    pub fn sides(&self, face: u32) -> &[u32] {
        &self.sides[self.starts[face as usize] as usize..self.starts[face as usize + 1] as usize]
    }

    /// The four corners of a face that has four.
    pub fn four(&self, face: u32) -> Option<[u32; 4]> {
        self.face(face).try_into().ok()
    }

    pub fn edges_at(&self, point: u32) -> &[u32] {
        &self.around[point as usize]
    }

    pub fn faces_at(&self, point: u32) -> &[u32] {
        &self.faces_at[point as usize]
    }

    /// The face on the other side of an edge.
    pub fn across(&self, edge: u32, face: u32) -> Option<u32> {
        let [a, b] = self.edges[edge as usize].faces;
        let other = if a == face { b } else { a };
        (other != NONE).then_some(other)
    }

    pub fn other_end(&self, edge: u32, point: u32) -> u32 {
        let [a, b] = self.edges[edge as usize].ends;
        if a == point { b } else { a }
    }

    pub fn place(&self, point: u32) -> Vec3 {
        self.points[point as usize]
    }

    pub fn middle(&self, face: u32) -> Vec3 {
        let corners = self.face(face);
        corners.iter().fold(Vec3::ZERO, |sum, i| sum + self.place(*i)) / corners.len() as f64
    }

    /// The rule of a point after so many steps.
    pub fn rule(&self, point: u32, steps: f64) -> Rule {
        if self.nodes[point as usize].sharp > steps {
            return Rule::Corner;
        }
        let mut ends = [0; 2];
        let mut count = 0;
        for &e in self.edges_at(point) {
            if self.edges[e as usize].sharp > steps {
                if count < 2 {
                    ends[count] = self.other_end(e, point);
                }
                count += 1;
            }
        }
        match count {
            0 | 1 => Rule::Smooth,
            2 => Rule::Crease(ends),
            _ => Rule::Corner,
        }
    }

    /// Where a rule moves a point.
    fn follow(&self, point: u32, rule: Rule) -> Vec3 {
        let p = self.place(point);
        match rule {
            Rule::Corner => p,
            Rule::Crease([a, b]) => (p * 6.0 + self.place(a) + self.place(b)) / 8.0,
            Rule::Smooth => {
                let n = self.faces_at(point).len() as f64;
                let edges = self.edges_at(point).iter();
                let ends = edges.fold(Vec3::ZERO, |sum, e| sum + (self.place(self.other_end(*e, point)) - p));
                let middles = self.faces_at(point).iter().fold(Vec3::ZERO, |sum, f| sum + (self.middle(*f) - p));
                p + (ends + middles) / (n * n)
            }
        }
    }

    /// Where a point goes in the next step.
    fn next_place(&self, point: u32) -> Vec3 {
        let (now, then) = (self.rule(point, 0.0), self.rule(point, 1.0));
        if now == then {
            return self.follow(point, now);
        }
        // What ends within this step says how much of the old rule still counts
        let own = self.nodes[point as usize].sharp;
        let all = self.edges_at(point).iter().map(|e| self.edges[*e as usize].sharp).chain([own]);
        let ending: Vec<f64> = all.filter(|s| *s > 0.0 && *s <= 1.0).collect();
        let part = ending.iter().sum::<f64>() / ending.len().max(1) as f64;
        self.follow(point, now) * part + self.follow(point, then) * (1.0 - part)
    }

    fn edge_place(&self, edge: &Edge) -> Vec3 {
        let middle = (self.place(edge.ends[0]) + self.place(edge.ends[1])) * 0.5;
        if edge.sharp >= 1.0 {
            return middle;
        }
        let beside = edge.faces.map(|face| if face == NONE { middle } else { self.middle(face) });
        let smooth = (middle * 2.0 + beside[0] + beside[1]) * 0.25;
        if edge.sharp > 0.0 { middle * edge.sharp + smooth * (1.0 - edge.sharp) } else { smooth }
    }

    /// The next step. The new points are the old ones, then those of the edges, then those of the faces.
    ///
    /// The faces of a face with four corners keep its directions: their first corner is the one next to its first. Those of
    /// a face with another number of corners begin in its corners, and each counts as a face of its own (`tags`).
    pub fn refined(&self) -> Net {
        let lost = Vec3::new(f64::NAN, f64::NAN, f64::NAN);
        let (old, edges) = (self.points.len() as u32, self.edges.len() as u32);
        let mut net = Net { starts: vec![0], ..Net::default() };
        for (i, node) in self.nodes.iter().enumerate() {
            net.points.push(if node.whole { self.next_place(i as u32) } else { lost });
            net.nodes.push(Node { sharp: (node.sharp - 1.0).max(0.0), whole: node.whole });
        }
        for edge in &self.edges {
            net.points.push(if edge.whole { self.edge_place(edge) } else { lost });
            net.nodes.push(Node { sharp: 0.0, whole: edge.whole });
        }
        for face in 0..self.count() {
            net.points.push(self.middle(face));
            net.nodes.push(Node { sharp: 0.0, whole: true });
        }
        // The two halves of each edge, then the edges from the middles of the sides to that of the face
        for (i, edge) in self.edges.iter().enumerate() {
            let sharp = (edge.sharp - 1.0).max(0.0);
            for end in edge.ends {
                net.edges.push(Edge { ends: [end, old + i as u32], faces: [NONE; 2], sharp, whole: edge.whole });
            }
        }
        let inner = net.edges.len() as u32;
        for face in 0..self.count() {
            for side in self.sides(face) {
                let ends = [old + side, old + edges + face];
                net.edges.push(Edge { ends, faces: [NONE; 2], sharp: 0.0, whole: true });
            }
        }
        let mut roots = 0;
        for face in 0..self.count() {
            let (corners, sides) = (self.face(face), self.sides(face));
            let (n, first, middle) = (corners.len(), self.starts[face as usize], old + edges + face);
            for k in 0..n {
                let before = (k + n - 1) % n;
                let half = |side: u32| 2 * side + u32::from(self.edges[side as usize].ends[1] == corners[k]);
                let mut four = [corners[k], old + sides[k], middle, old + sides[before]];
                let mut own =
                    [half(sides[k]), inner + first + k as u32, inner + first + before as u32, half(sides[before])];
                let tag = if n == 4 {
                    four.rotate_right(k);
                    own.rotate_right(k);
                    let Tag { root, at: [i, j] } = self.tags[face as usize];
                    Tag { root, at: [2 * i + u32::from(k == 1 || k == 2), 2 * j + u32::from(k >= 2)] }
                } else {
                    Tag { root: roots + k as u32, at: [0; 2] }
                };
                let number = net.tags.len() as u32;
                for side in own {
                    let faces = &mut net.edges[side as usize].faces;
                    faces[usize::from(faces[0] != NONE)] = number;
                }
                net.corners.extend(four);
                net.sides.extend(own);
                net.starts.push(net.corners.len() as u32);
                net.tags.push(tag);
            }
            roots += n as u32;
        }
        net.index();
        net
    }

    /// The faces that are named and all faces that meet them in a point: a net of its own. Points keep no numbers.
    pub fn part(&self, faces: &[u32]) -> Net {
        self.part_keeping(faces, 0)
    }

    /// The same, but so many points at the beginning keep their numbers. All of them have to be in the part.
    pub fn part_keeping(&self, faces: &[u32], keep: usize) -> Net {
        let mut chosen = vec![false; self.count() as usize];
        for &face in faces {
            for &corner in self.face(face) {
                self.faces_at(corner).iter().for_each(|f| chosen[*f as usize] = true);
            }
        }
        let mut net = Net { starts: vec![0], ..Net::default() };
        let mut points = vec![NONE; self.points.len()];
        let mut edges = vec![NONE; self.edges.len()];
        let is_whole = |i: u32| self.nodes[i as usize].whole && self.faces_at(i).iter().all(|f| chosen[*f as usize]);
        for i in 0..keep {
            points[i] = i as u32;
            net.points.push(self.points[i]);
            net.nodes.push(Node { sharp: self.nodes[i].sharp, whole: is_whole(i as u32) });
        }
        for face in (0..self.count()).filter(|f| chosen[*f as usize]) {
            let number = net.tags.len() as u32;
            for (&corner, &side) in self.face(face).iter().zip(self.sides(face)) {
                for i in [corner, self.other_end(side, corner)] {
                    if points[i as usize] == NONE {
                        points[i as usize] = net.points.len() as u32;
                        net.points.push(self.place(i));
                        net.nodes.push(Node { sharp: self.nodes[i as usize].sharp, whole: is_whole(i) });
                    }
                }
                if edges[side as usize] == NONE {
                    edges[side as usize] = net.edges.len() as u32;
                    let old = &self.edges[side as usize];
                    let whole = old.whole && old.faces.iter().all(|f| *f == NONE || chosen[*f as usize]);
                    let ends = old.ends.map(|i| points[i as usize]);
                    net.edges.push(Edge { ends, faces: [NONE; 2], sharp: old.sharp, whole });
                }
                let own = edges[side as usize];
                let beside = &mut net.edges[own as usize].faces;
                beside[usize::from(beside[0] != NONE)] = number;
                net.corners.push(points[corner as usize]);
                net.sides.push(own);
            }
            net.starts.push(net.corners.len() as u32);
            net.tags.push(self.tags[face as usize]);
        }
        net.index();
        net
    }

    /// The same net as a cage. Rims are no creases there.
    pub fn cage(&self) -> Cage {
        let faces = (0..self.count()).map(|face| self.face(face).to_vec()).collect();
        let creases = self.edges.iter().filter(|e| e.sharp > 0.0 && e.faces[1] != NONE);
        let corners = self.nodes.iter().enumerate().filter(|(_, node)| node.sharp > 0.0);
        Cage {
            points: self.points.clone(),
            faces,
            creases: creases.map(|e| (edge(e.ends[0], e.ends[1]), e.sharp)).collect(),
            corners: corners.map(|(i, node)| (i as u32, node.sharp)).collect(),
        }
    }

    /// The faces around a point in their order, counter-clockwise, and the points at the ends of the edges between them:
    /// `ends[k]` and `ends[k + 1]` belong to `faces[k]`. All around the point there are as many of both, and the last face
    /// ends at the first point. With sharp edges the walk goes from one to the next through the sector that holds `face`,
    /// and there is one point more.
    pub fn sector(&self, point: u32, face: u32) -> Sector {
        let side_out = |face: u32| {
            let at = self.face(face).iter().position(|p| *p == point).unwrap_or(0);
            let n = self.face(face).len();
            // The side that leaves the point and the one that comes to it
            (self.sides(face)[at], self.sides(face)[(at + n - 1) % n])
        };
        let is_sharp = |edge: u32| self.edges[edge as usize].sharp > 0.0;
        let limit = self.faces_at(point).len();
        let mut first = face;
        let mut round = true;
        // Clockwise to the first sharp edge
        for _ in 0..limit {
            let (out, _) = side_out(first);
            let next = self.across(out, first).filter(|_| !is_sharp(out));
            let Some(next) = next else {
                round = false;
                break;
            };
            first = next;
        }
        let (mut faces, mut edges) = (Vec::new(), Vec::new());
        let mut now = first;
        for _ in 0..limit {
            let (out, back) = side_out(now);
            faces.push(now);
            edges.push(out);
            let next = self.across(back, now).filter(|_| !is_sharp(back));
            if next.is_none() {
                edges.push(back);
                break;
            }
            now = next.unwrap_or(now);
            if now == first {
                break;
            }
        }
        Sector { faces, edges, round }
    }
}

/// Faces around a point, see `Net::sector`.
#[derive(Clone, Debug)]
pub(crate) struct Sector {
    pub faces: Vec<u32>,
    pub edges: Vec<u32>,
    /// No sharp edge ends here: the faces go all around.
    pub round: bool,
}
