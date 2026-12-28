// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A tree of boxes over the triangles, which finds the ones near another.

use super::facets::Triangle;
use num::Vec3;

const LEAF: usize = 4;

struct Node {
    low: Vec3,
    high: Vec3,
    /// The range of its triangles in `order`.
    first: usize,
    last: usize,
    /// The greatest number of its triangles.
    greatest: u32,
    /// Its second half; the first one follows directly behind it. Zero for a leaf.
    second: usize,
}

pub(super) struct Tree {
    boxes: Vec<[Vec3; 2]>,
    order: Vec<u32>,
    nodes: Vec<Node>,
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
        let mut tree = Tree { order: (0..boxes.len() as u32).collect(), boxes, nodes: Vec::new() };
        if !triangles.is_empty() {
            tree.grow(0, triangles.len());
        }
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
        let greatest = part.iter().copied().max().unwrap_or(0);
        self.nodes.push(Node { low: from, high: to, first, last, greatest, second: 0 });
        if last - first <= LEAF {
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

    /// Puts into `found` the triangles after this one whose boxes come within `margin` of its box.
    pub fn near(&self, one: usize, margin: f64, found: &mut Vec<u32>) {
        let by = Vec3::new(margin, margin, margin);
        let wanted = [self.boxes[one][0] - by, self.boxes[one][1] + by];
        let one = one as u32;
        // Halves of at most 2^32 triangles are never deeper than this
        let mut open = [0; 64];
        let mut count = 1;
        while count > 0 {
            count -= 1;
            let here = open[count];
            let node = &self.nodes[here];
            if node.greatest <= one || !overlap([node.low, node.high], wanted) {
                continue;
            }
            if node.second == 0 {
                let own = self.order[node.first..node.last].iter();
                found.extend(own.filter(|&&i| i > one && overlap(self.boxes[i as usize], wanted)));
            } else {
                (open[count], open[count + 1]) = (node.second, here + 1);
                count += 2;
            }
        }
    }
}
