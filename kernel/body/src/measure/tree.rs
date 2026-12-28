// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The boxes in which a body finds its triangles.

use super::Bounds;
use super::check::{NONE, check, corners, neighbours, pieces};
use crate::Mesh;
use num::{Result, Vec3};

/// The triangles of a body in a tree of boxes, which finds the ones near a place without looking at all of them.
/// Build it once per body and ask it as often as you like; it keeps its own copy of the triangles.
#[derive(Clone, Debug)]
pub struct Tree {
    pub(super) nodes: Vec<Node>,
    /// In the order of the leaves.
    pub(super) triangles: Vec<[Vec3; 3]>,
    /// The number of each of them in the mesh.
    pub(super) numbers: Vec<u32>,
    /// Whether the triangles enclose a volume.
    pub(super) closed: bool,
    /// One point of each piece that hangs together.
    pub(super) pieces: Vec<Vec3>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Node {
    pub bounds: Bounds,
    /// A leaf holds `count` triangles from `start` on. Otherwise `count` is 0, and the two halves are the next node
    /// and the node `start`.
    pub start: u32,
    pub count: u32,
}

const LEAF: usize = 4;

struct Item {
    bounds: Bounds,
    middle: Vec3,
    number: u32,
}

impl Tree {
    /// The tree for a solid or a surface body. A mesh without triangles is refused; one whose numbers refer to nothing,
    /// or with more than two triangles at an edge, is `broken`.
    pub fn new(mesh: &Mesh) -> Result<Tree> {
        check(mesh)?;
        let neighbours = neighbours(mesh)?;
        let triangles: Vec<[Vec3; 3]> = (0..mesh.triangles.len()).map(|t| corners(mesh, t)).collect();
        let (_, first) = pieces(&neighbours, |_, _| true);
        let pieces = first.iter().map(|&triangle| triangles[triangle as usize][0]).collect();
        Ok(Tree::build(&triangles, neighbours.iter().all(|&other| other != NONE), pieces))
    }

    /// Finds only some of the triangles of a mesh, those with these numbers. They enclose nothing.
    pub(crate) fn of(mesh: &Mesh, numbers: &[u32]) -> Tree {
        let triangles: Vec<[Vec3; 3]> = numbers.iter().map(|&t| corners(mesh, t as usize)).collect();
        let mut tree = Tree::build(&triangles, false, Vec::new());
        tree.numbers.iter_mut().for_each(|number| *number = numbers[*number as usize]);
        tree
    }

    /// A line from point to point, or a single point: for the distance between a body and an axis, an edge or a
    /// point. `None` without points, and where a coordinate is not a finite number.
    pub fn line(points: &[Vec3]) -> Option<Tree> {
        let first = *points.first()?;
        if !points.iter().all(|p| p.is_finite()) {
            return None;
        }
        let stretches: Vec<[Vec3; 3]> = match points.len() {
            1 => vec![[first; 3]],
            _ => points.windows(2).map(|ends| [ends[0], ends[1], ends[1]]).collect(),
        };
        Some(Tree::build(&stretches, false, vec![first]))
    }

    /// The box around everything, along x, y and z.
    pub fn bounds(&self) -> Bounds {
        self.nodes[0].bounds
    }

    pub(super) fn build(triangles: &[[Vec3; 3]], closed: bool, pieces: Vec<Vec3>) -> Tree {
        let mut items: Vec<Item> = triangles
            .iter()
            .enumerate()
            .map(|(number, triangle)| {
                let bounds = Bounds::of(triangle);
                Item { bounds, middle: bounds.middle(), number: number as u32 }
            })
            .collect();
        let mut nodes = Vec::with_capacity(items.len());
        split(&mut items, 0, &mut nodes);
        Tree {
            nodes,
            triangles: items.iter().map(|item| triangles[item.number as usize]).collect(),
            numbers: items.iter().map(|item| item.number).collect(),
            closed,
            pieces,
        }
    }
}

/// Adds the nodes for these items, which start at `start` in the order of the leaves.
fn split(items: &mut [Item], start: usize, nodes: &mut Vec<Node>) {
    let mut bounds = Bounds::NOTHING;
    let mut middles = Bounds::NOTHING;
    for item in items.iter() {
        bounds.add(item.bounds.min);
        bounds.add(item.bounds.max);
        middles.add(item.middle);
    }
    let this = nodes.len();
    nodes.push(Node { bounds, start: start as u32, count: items.len() as u32 });
    if items.len() <= LEAF {
        return;
    }
    let spread = middles.size();
    let half = items.len() / 2;
    // Equal middles are told apart by the number, so that each half is always the same set.
    if spread.x >= spread.y && spread.x >= spread.z {
        items.select_nth_unstable_by(half, |a, b| a.middle.x.total_cmp(&b.middle.x).then(a.number.cmp(&b.number)));
    } else if spread.y >= spread.z {
        items.select_nth_unstable_by(half, |a, b| a.middle.y.total_cmp(&b.middle.y).then(a.number.cmp(&b.number)));
    } else {
        items.select_nth_unstable_by(half, |a, b| a.middle.z.total_cmp(&b.middle.z).then(a.number.cmp(&b.number)));
    }
    let (left, right) = items.split_at_mut(half);
    split(left, start, nodes);
    nodes[this].start = nodes.len() as u32;
    nodes[this].count = 0;
    split(right, start + half, nodes);
}
