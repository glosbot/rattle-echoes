// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles for an area with holes, between the given border points and no others.
//!
//! First the border becomes one closed way per area: a hole is tied to the rest by a double edge, and where the border
//! touches itself, the way is led along the area. Then ears are cut off, the shortest cut first. Every decision uses
//! exact signs, so a sound border always ends in triangles that fill the area without overlap. Then edges are flipped
//! until no triangle is thinner than it has to be (Delaunay).
//!
//! A border that crosses itself by a rounding fault is settled first: in a copy, what almost touches is made to touch.
//! One that is wrong altogether gets triangles too, with the same edges at the border.

mod ears;
mod flips;
mod ties;

use crate::border::Border;
use crate::boxes::{Box2, Tree};
use crate::lines::{area_of, turn};
use ears::{Ear, Waiting};
use num::{Result, Vec2};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// What almost touches is made to touch up to this share of the size of the whole.
const LEAST: f64 = 1e-5;

/// What [`triangulate`] found.
#[derive(Clone, Debug, PartialEq)]
pub struct Triangles {
    /// Three numbers of points, counter-clockwise. Clockwise when the border runs the wrong way round.
    pub triangles: Vec<[u32; 3]>,
    /// 0 for a sound border. Otherwise it crosses itself, a hole lies outside or one area lies in another, and this says
    /// about how far triangles reach over each other or over the border: as little as the border's own fault when that
    /// is below a millionth of the size, such as rounding; more, up to infinite, for a border that is wrong altogether.
    pub fault: f64,
}

/// Fills the area between closed loops with triangles. Each loop lists the numbers of its points; the area lies to the
/// left of it, so an outer border runs counter-clockwise and a hole clockwise. The loops may come in any order and
/// may belong to several separate areas, also to one inside the hole of another.
///
/// - Every border edge is an edge of exactly one triangle, in the direction of the loop. Every other edge belongs to
///   two triangles, in opposite directions. So neighbouring faces that share their border points fit together. This
///   holds for an unsound border too.
/// - No points are added and none is left out, also when many lie in one line.
/// - A triangle without area appears only where the border touches itself and has different point numbers in the same
///   place, or where a point lies on an edge without being an end of it. Nothing else could connect those edges.
/// - Where a loop runs out and back on itself, into the area or away from it, the same point numbers on both ways let
///   the two ways meet each other: each is the neighbour of the other or of a triangle.
/// - A loop with fewer than three points has no area and is passed over.
/// - A border that runs the wrong way round as a whole, so that its loops enclose less than nothing, is filled as well.
///   The triangles then run clockwise, as the loops do, and the fault is infinite.
///
/// One that is wrong in part, such as a single loop of many that runs the wrong way, can take minutes when it has many
/// thousand points: [`triangulate_within`] gives such a border back unfilled.
pub fn triangulate(points: &[Vec2], loops: &[Vec<u32>]) -> Result<Triangles> {
    let border = Border::new(points, loops)?;
    Ok(fill(border, f64::INFINITY).expect("no fault is larger than infinite"))
}

/// The triangles of [`triangulate`], or `None` when their fault is larger than `most`. A border that crosses itself
/// deeper than that is not filled first, which can take minutes for one of many thousand points.
pub fn triangulate_within(points: &[Vec2], loops: &[Vec<u32>], most: f64) -> Result<Option<Vec<[u32; 3]>>> {
    let found = fill(Border::new(points, loops)?, most);
    Ok(found.filter(|found| found.fault <= most).map(|found| found.triangles))
}

/// `None` as soon as it is certain that the fault is larger than `most`.
fn fill(border: Border, most: f64) -> Option<Triangles> {
    if let [a, b, c] = border.at[..] {
        let fault = if turn(a, b, c) < 0 { f64::INFINITY } else { 0.0 };
        return Some(Triangles { triangles: vec![[border.name[0], border.name[1], border.name[2]]], fault });
    }
    let all = Box2::around(&border.at);
    let size = (all.high - all.low).length();
    if border.is_turned(LEAST * size) {
        if most < f64::INFINITY {
            return None;
        }
        let mut found = fill(border.turned(), most)?;
        found.triangles.iter_mut().for_each(|t| t.reverse());
        return Some(Triangles { fault: f64::INFINITY, ..found });
    }
    let mut cutter = Cutter::new(border);
    // The fault is never smaller than the deepest crossing.
    if cutter.depth > most {
        return None;
    }
    let sound = cutter.crossings.is_empty();
    if sound {
        cutter.fill();
        if cutter.fault == 0.0 {
            return Some(Triangles { triangles: cutter.triangles(), fault: 0.0 });
        }
    }
    // Mostly a fault is no larger than some rounding. Then what almost touches is made to touch, in a copy.
    let (depth, limit) = (cutter.depth, LEAST * size);
    let mut reach = (4.0 * depth).max(1e-14 * size);
    if sound && cutter.fault.is_finite() && cutter.fault >= limit {
        reach = limit;
    }
    while reach < limit {
        let settled = cutter.border.settled(reach);
        let mut other = Cutter::new(settled.border);
        if other.crossings.is_empty() {
            other.fill();
            if other.fault == 0.0 {
                let triangles = [settled.splits, other.triangles()].concat();
                return Some(Triangles { triangles, fault: depth.max(settled.moved).max(f64::MIN_POSITIVE) });
            }
        }
        reach *= 16.0;
    }
    if !sound {
        cutter.fill();
    }
    Some(Triangles { triangles: cutter.triangles(), fault: cutter.fault })
}

const NONE: u32 = u32::MAX;

/// What lies on the other side of an edge.
#[derive(Clone, Copy, PartialEq)]
enum Beyond {
    Border,
    /// The edge of a finished triangle: three times its number, plus 0, 1 or 2.
    Triangle(u32),
    /// The other side of this double edge between a hole and the rest.
    Tie(u32),
}

/// A corner of what is left to fill. A corner of the border has two nodes once a double edge starts there.
struct Node {
    corner: u32,
    previous: u32,
    next: u32,
    /// Behind the edge to the next node.
    beyond: Beyond,
    alive: bool,
    /// Counts the changes of its neighbours, so that older entries in the queue are recognised.
    stamp: u32,
    /// Another node of the same corner, one in a chain that starts at the corner's first node.
    twin: u32,
    /// The first in the chain of ears that this node stands in the way of.
    waiting: u32,
    /// The closed way that it belongs to.
    ring: u32,
}

struct Cutter {
    border: Border,
    /// Loops that are tied together: the number of another one of them, or its own for the first.
    group: Vec<u32>,
    /// Does the group of this first loop have an outer border?
    has_outer: Vec<bool>,
    /// Pairs of border edges that cross, both ways round, sorted.
    crossings: Vec<(u32, u32)>,
    /// How deep the deepest of them is.
    depth: f64,
    /// A corner's first node has the corner's number.
    nodes: Vec<Node>,
    /// The double edges: their ends, and the first triangle that lies at one.
    ties: Vec<(Vec2, Vec2)>,
    tie_edge: Vec<u32>,
    queue: BinaryHeap<Reverse<Ear>>,
    /// Nodes whose neighbours lie in the same place, for when no real ear is left.
    folds: BinaryHeap<Reverse<Ear>>,
    /// All nodes with the fault that each would make, once nothing else is left.
    bad: BinaryHeap<Reverse<Ear>>,
    stuck: bool,
    waiting: Vec<Waiting>,
    /// Three corners per triangle, and for each edge the same edge in the neighbouring triangle.
    corners: Vec<u32>,
    across: Vec<u32>,
    fault: f64,
}

impl Cutter {
    fn new(border: Border) -> Cutter {
        let count = border.at.len();
        let mut nodes: Vec<Node> = Vec::with_capacity(count + 2 * border.starts.len());
        for i in 0..count {
            nodes.push(Node {
                corner: i as u32,
                previous: 0,
                next: border.end_of(i) as u32,
                beyond: Beyond::Border,
                alive: true,
                stamp: 0,
                twin: NONE,
                waiting: NONE,
                ring: NONE,
            });
        }
        for i in 0..count {
            nodes[border.end_of(i)].previous = i as u32;
        }
        let (crossings, depth) = border.crossings();
        Cutter {
            group: (0..border.starts.len() as u32 - 1).collect(),
            has_outer: vec![false; border.starts.len() - 1],
            fault: if crossings.is_empty() { 0.0 } else { depth.max(f64::MIN_POSITIVE) },
            border,
            crossings,
            depth,
            nodes,
            ties: Vec::new(),
            tie_edge: Vec::new(),
            queue: BinaryHeap::new(),
            folds: BinaryHeap::new(),
            bad: BinaryHeap::new(),
            stuck: false,
            waiting: Vec::new(),
            corners: Vec::with_capacity(3 * count),
            across: Vec::with_capacity(3 * count),
        }
    }

    fn fill(&mut self) {
        self.tie_touching_corners();
        self.tie_holes();
        self.cut_ears();
        self.flip_edges();
        if self.fault == 0.0 {
            self.fault = self.overlap();
        }
    }

    /// Without crossings, areas with their own outer borders can only overlap when one lies in another as a whole.
    /// Says how large that one is.
    fn overlap(&self) -> f64 {
        if (0..self.group.len()).filter(|&i| self.group[i] as usize == i).count() < 2 {
            return 0.0;
        }
        let at = |corner: u32| self.border.at[corner as usize];
        let triangles: Vec<[Vec2; 3]> = self.corners.chunks(3).map(|t| [at(t[0]), at(t[1]), at(t[2])]).collect();
        let groups: Vec<usize> = self.corners.chunks(3).map(|t| self.group_of(t[0])).collect();
        let mut largest = vec![(0.0, 0); self.group.len()];
        let mut bounds = vec![Box2::NOTHING; self.group.len()];
        for (i, (t, &group)) in triangles.iter().zip(&groups).enumerate() {
            let area = area_of(t);
            if area > largest[group].0 {
                largest[group] = (area, i);
            }
            bounds[group] = bounds[group].and(Box2::around(t));
        }
        let extent = |group: usize| (bounds[group].high - bounds[group].low).length();
        let tree = Tree::new(triangles.iter().map(|t| Box2::around(t)).collect());
        let mut overlap = 0f64;
        for (group, &(_, i)) in largest.iter().enumerate().filter(|(_, largest)| largest.0 > 0.0) {
            let [a, b, c] = triangles[i];
            let middle = (a + b + c) * (1.0 / 3.0);
            tree.visit(&Box2::around(&[middle]), &mut |j| {
                let [a, b, c] = triangles[j];
                let inside = turn(a, b, middle) > 0 && turn(b, c, middle) > 0 && turn(c, a, middle) > 0;
                if inside && groups[j] != group {
                    overlap = overlap.max(extent(group).min(extent(groups[j])));
                }
                true
            });
        }
        overlap
    }

    fn triangles(&self) -> Vec<[u32; 3]> {
        let triangles =
            self.corners.chunks(3).map(|t| [t[0], t[1], t[2]].map(|corner| self.border.name[corner as usize]));
        // Where a point is used twice, a triangle between the point and itself only held the two uses together.
        triangles.filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).collect()
    }

    fn place(&self, node: u32) -> Vec2 {
        self.border.at[self.nodes[node as usize].corner as usize]
    }

    fn around(&self, node: u32) -> (u32, u32) {
        let n = &self.nodes[node as usize];
        (n.previous, n.next)
    }

    fn group_of(&self, corner: u32) -> usize {
        let mut group = self.border.loop_of[corner as usize];
        while self.group[group as usize] != group {
            group = self.group[group as usize];
        }
        group as usize
    }
}
