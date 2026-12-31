// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A tree of boxes over the triangles, which finds the pairs near each other.

use super::facets::Triangle;
use num::Vec3;

const LEAF: usize = 8;

struct Node {
    low: Vec3,
    high: Vec3,
    /// The range of its triangles in `order`.
    first: usize,
    last: usize,
    /// Its second half; the first one follows directly behind it. Zero for a leaf.
    second: usize,
}

pub(super) struct Tree {
    /// In the order of `order`, so that those of a leaf lie side by side.
    boxes: Vec<[Vec3; 2]>,
    order: Vec<u32>,
    nodes: Vec<Node>,
    leaves: Vec<u32>,
}

fn low(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}

fn high(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}

fn overlap(a: [Vec3; 2], b: [Vec3; 2]) -> bool {
    a[0].x <= b[1].x && b[0].x <= a[1].x && a[0].y <= b[1].y && b[0].y <= a[1].y && a[0].z <= b[1].z && b[0].z <= a[1].z
}

impl Tree {
    pub fn new(triangles: &[Triangle]) -> Tree {
        let boxes: Vec<[Vec3; 2]> = triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.corners;
                [low(low(a, b), c), high(high(a, b), c)]
            })
            .collect();
        let mut tree = Tree { order: (0..boxes.len() as u32).collect(), boxes, nodes: Vec::new(), leaves: Vec::new() };
        if !triangles.is_empty() {
            tree.grow(0, triangles.len());
        }
        tree.boxes = tree.order.iter().map(|&i| tree.boxes[i as usize]).collect();
        tree
    }

    fn grow(&mut self, first: usize, last: usize) {
        let boxes = &self.boxes;
        let part = &mut self.order[first..last];
        let none = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let (from, to) = part
            .iter()
            .fold((none, -none), |(from, to), &i| (low(from, boxes[i as usize][0]), high(to, boxes[i as usize][1])));
        let here = self.nodes.len();
        self.nodes.push(Node { low: from, high: to, first, last, second: 0 });
        if last - first <= LEAF {
            self.leaves.push(here as u32);
            return;
        }
        let size = to - from;
        let key = |i: u32| {
            let [a, b] = boxes[i as usize];
            if size.x >= size.y && size.x >= size.z {
                a.x + b.x
            } else if size.y >= size.z {
                a.y + b.y
            } else {
                a.z + b.z
            }
        };
        let half = (last - first) / 2;
        // The number breaks ties, so the halves are always the same
        part.select_nth_unstable_by(half, |&a, &b| key(a).total_cmp(&key(b)).then(a.cmp(&b)));
        self.grow(first, first + half);
        self.nodes[here].second = self.nodes.len();
        self.grow(first + half, last);
    }

    /// How many leaves there are. Every pair belongs to one of them.
    pub fn leaves(&self) -> usize {
        self.leaves.len()
    }

    /// Gives `found` the pairs of a leaf whose boxes come within `margin` of each other, the smaller number first. All
    /// leaves together give each pair once.
    pub fn pairs(&self, leaf: usize, margin: f64, found: &mut impl FnMut(u32, u32)) {
        let by = Vec3::new(margin, margin, margin);
        let own = &self.nodes[self.leaves[leaf] as usize];
        let wanted = [own.low - by, own.high + by];
        // Halves of at most 2^32 triangles are never deeper than this
        let mut open = [0; 64];
        let mut count = 1;
        while count > 0 {
            count -= 1;
            let here = open[count];
            let node = &self.nodes[here];
            // What stands before this leaf has found its pairs already
            if node.last <= own.first || !overlap([node.low, node.high], wanted) {
                continue;
            }
            if node.second != 0 {
                (open[count], open[count + 1]) = (node.second, here + 1);
                count += 2;
                continue;
            }
            for a in own.first..own.last {
                let wide = [self.boxes[a][0] - by, self.boxes[a][1] + by];
                for b in node.first.max(a + 1)..node.last {
                    if overlap(self.boxes[b], wide) {
                        let (a, b) = (self.order[a], self.order[b]);
                        found(a.min(b), a.max(b));
                    }
                }
            }
        }
    }
}
