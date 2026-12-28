// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A tree over many boxes, to find quickly those that touch a given box or lie close to a point.

use num::Vec2;
use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box2 {
    pub low: Vec2,
    pub high: Vec2,
}

impl Box2 {
    pub const NOTHING: Box2 = Box2 {
        low: Vec2 { x: f64::INFINITY, y: f64::INFINITY },
        high: Vec2 { x: f64::NEG_INFINITY, y: f64::NEG_INFINITY },
    };

    pub fn around(points: &[Vec2]) -> Box2 {
        points.iter().fold(Box2::NOTHING, |all, &p| all.and(Box2 { low: p, high: p }))
    }

    pub fn and(self, other: Box2) -> Box2 {
        Box2 {
            low: Vec2::new(self.low.x.min(other.low.x), self.low.y.min(other.low.y)),
            high: Vec2::new(self.high.x.max(other.high.x), self.high.y.max(other.high.y)),
        }
    }

    /// Larger by a margin on every side.
    pub fn wider(self, margin: f64) -> Box2 {
        let margin = Vec2::new(margin, margin);
        Box2 { low: self.low - margin, high: self.high + margin }
    }

    pub fn touches(&self, other: &Box2) -> bool {
        self.low.x <= other.high.x
            && other.low.x <= self.high.x
            && self.low.y <= other.high.y
            && other.low.y <= self.high.y
    }

    fn distance(&self, p: Vec2) -> f64 {
        let x = (self.low.x - p.x).max(p.x - self.high.x).max(0.0);
        let y = (self.low.y - p.y).max(p.y - self.high.y).max(0.0);
        x * x + y * y
    }
}

const LEAF: usize = 6;

struct Branch {
    bounds: Box2,
    /// The range of its boxes in `order`.
    first: usize,
    last: usize,
    /// Its second half; the first half follows directly behind it. Zero for a leaf.
    second: usize,
}

pub struct Tree {
    boxes: Vec<Box2>,
    order: Vec<u32>,
    branches: Vec<Branch>,
}

impl Tree {
    pub fn new(boxes: Vec<Box2>) -> Tree {
        let count = boxes.len();
        let mut tree = Tree { order: (0..count as u32).collect(), boxes, branches: Vec::new() };
        if count > 0 {
            tree.grow(0, count);
        }
        tree
    }

    fn grow(&mut self, first: usize, last: usize) {
        let boxes = &self.boxes;
        let part = &mut self.order[first..last];
        let bounds = part.iter().fold(Box2::NOTHING, |all, &i| all.and(boxes[i as usize]));
        let here = self.branches.len();
        self.branches.push(Branch { bounds, first, last, second: 0 });
        if last - first <= LEAF {
            part.sort_unstable();
            return;
        }
        let size = bounds.high - bounds.low;
        let key = |i: u32| {
            let b = &boxes[i as usize];
            if size.x >= size.y { b.low.x + b.high.x } else { b.low.y + b.high.y }
        };
        let half = (last - first) / 2;
        // The number breaks ties, so the halves do not depend on how the library sorts.
        part.select_nth_unstable_by(half, |&a, &b| key(a).total_cmp(&key(b)).then(a.cmp(&b)));
        self.grow(first, first + half);
        self.branches[here].second = self.branches.len();
        self.grow(first + half, last);
    }

    /// Calls `visit` with the number of every box that touches `area`, until it answers false.
    pub fn visit(&self, area: &Box2, visit: &mut impl FnMut(usize) -> bool) {
        let mut open = [0usize; 64];
        let mut count = if self.branches.is_empty() { 0 } else { 1 };
        while count > 0 {
            count -= 1;
            let here = open[count];
            let branch = &self.branches[here];
            if !branch.bounds.touches(area) {
                continue;
            }
            if branch.second == 0 {
                for &i in &self.order[branch.first..branch.last] {
                    if self.boxes[i as usize].touches(area) && !visit(i as usize) {
                        return;
                    }
                }
            } else {
                open[count] = branch.second;
                open[count + 1] = here + 1;
                count += 2;
            }
        }
    }

    /// The boxes from near to far; those equally far by their number.
    pub fn near(&self, point: Vec2) -> Near<'_> {
        let mut heap = BinaryHeap::new();
        if let Some(root) = self.branches.first() {
            heap.push(Reverse(Found { distance: root.bounds.distance(point), leaf: false, number: 0 }));
        }
        Near { tree: self, point, heap }
    }
}

pub struct Near<'a> {
    tree: &'a Tree,
    point: Vec2,
    heap: BinaryHeap<Reverse<Found>>,
}

/// A branch, or a box when `leaf` is true. Branches come before boxes that are equally far.
#[derive(Clone, Copy)]
struct Found {
    distance: f64,
    leaf: bool,
    number: usize,
}

impl Ord for Found {
    fn cmp(&self, other: &Found) -> Ordering {
        self.distance.total_cmp(&other.distance).then(self.leaf.cmp(&other.leaf)).then(self.number.cmp(&other.number))
    }
}

impl PartialOrd for Found {
    fn partial_cmp(&self, other: &Found) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Found {
    fn eq(&self, other: &Found) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Found {}

impl Iterator for Near<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        while let Some(Reverse(found)) = self.heap.pop() {
            if found.leaf {
                return Some(found.number);
            }
            let branch = &self.tree.branches[found.number];
            if branch.second == 0 {
                for &i in &self.tree.order[branch.first..branch.last] {
                    let distance = self.tree.boxes[i as usize].distance(self.point);
                    self.heap.push(Reverse(Found { distance, leaf: true, number: i as usize }));
                }
            } else {
                for number in [found.number + 1, branch.second] {
                    let distance = self.tree.branches[number].bounds.distance(self.point);
                    self.heap.push(Reverse(Found { distance, leaf: false, number }));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_a_plain_search_finds() {
        let mut random = crate::test::Random::new(1);
        let boxes: Vec<Box2> = (0..700)
            .map(|_| {
                let low = Vec2::new(random.below(100) as f64, random.below(100) as f64);
                Box2 { low, high: low + Vec2::new(random.below(8) as f64, random.below(8) as f64) }
            })
            .collect();
        let tree = Tree::new(boxes.clone());
        for wanted in &boxes[..100] {
            let mut found = Vec::new();
            tree.visit(wanted, &mut |i| {
                found.push(i);
                true
            });
            found.sort_unstable();
            let plain: Vec<usize> = (0..boxes.len()).filter(|&i| boxes[i].touches(wanted)).collect();
            assert_eq!(found, plain);

            let mut plain: Vec<usize> = (0..boxes.len()).collect();
            plain.sort_by(|&a, &b| boxes[a].distance(wanted.low).total_cmp(&boxes[b].distance(wanted.low)));
            assert_eq!(tree.near(wanted.low).collect::<Vec<_>>(), plain);
        }
    }
}
