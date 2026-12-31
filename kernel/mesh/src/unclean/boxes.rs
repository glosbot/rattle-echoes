// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which boxes of a heap touch each other, without looking at all pairs.

/// The smallest and the largest numbers along the three axes.
#[derive(Clone, Copy, Debug)]
pub struct Box3 {
    pub low: [f64; 3],
    pub high: [f64; 3],
}

impl Box3 {
    pub const NOTHING: Box3 = Box3 { low: [f64::INFINITY; 3], high: [f64::NEG_INFINITY; 3] };

    pub fn of(points: &[[f64; 3]]) -> Box3 {
        let mut all = Box3::NOTHING;
        points.iter().for_each(|p| all.add(&Box3 { low: *p, high: *p }));
        all
    }

    pub fn add(&mut self, other: &Box3) {
        for k in 0..3 {
            self.low[k] = self.low[k].min(other.low[k]);
            self.high[k] = self.high[k].max(other.high[k]);
        }
    }

    pub fn meets(&self, other: &Box3) -> bool {
        (0..3).all(|k| self.low[k] <= other.high[k] && other.low[k] <= self.high[k])
    }

    pub fn holds(&self, p: &[f64; 3]) -> bool {
        (0..3).all(|k| self.low[k] <= p[k] && p[k] <= self.high[k])
    }

    fn middle(&self, axis: usize) -> f64 {
        self.low[axis] / 2.0 + self.high[axis] / 2.0
    }
}

/// So many boxes stay together at the ends of the tree.
const LEAF: usize = 6;

struct Node {
    around: Box3,
    /// The boxes of an end: from here on in `order`, and how many. Otherwise 0, and the first number is the second half;
    /// the first half is the next node.
    from: usize,
    count: usize,
}

/// Boxes that lie in boxes, down to a few.
pub struct Tree {
    nodes: Vec<Node>,
    order: Vec<u32>,
    boxes: Vec<Box3>,
}

impl Tree {
    pub fn new(boxes: Vec<Box3>) -> Tree {
        let mut tree = Tree { nodes: Vec::new(), order: (0..boxes.len() as u32).collect(), boxes };
        let mut order = std::mem::take(&mut tree.order);
        if !order.is_empty() {
            tree.split(&mut order, 0);
        }
        tree.order = order;
        tree
    }

    fn split(&mut self, order: &mut [u32], from: usize) {
        let mut around = Box3::NOTHING;
        order.iter().for_each(|&i| around.add(&self.boxes[i as usize]));
        let this = self.nodes.len();
        self.nodes.push(Node { around, from, count: order.len() });
        if order.len() <= LEAF {
            return;
        }
        let wide = |k: usize| around.high[k] - around.low[k];
        let axis = (1..3).fold(0, |best, k| if wide(k) > wide(best) { k } else { best });
        let half = order.len() / 2;
        let boxes = &self.boxes;
        let place = |i: u32| boxes[i as usize].middle(axis);
        order.select_nth_unstable_by(half, |a, b| place(*a).total_cmp(&place(*b)).then(a.cmp(b)));
        let (first, second) = order.split_at_mut(half);
        self.split(first, from);
        self.nodes[this].from = self.nodes.len();
        self.nodes[this].count = 0;
        self.split(second, from + half);
    }

    /// Calls `found` with every box that touches this one, until it says that this is enough by `false`.
    pub fn each(&self, wanted: &Box3, mut found: impl FnMut(u32) -> bool) {
        if self.nodes.is_empty() {
            return;
        }
        let mut waiting = vec![0];
        while let Some(i) = waiting.pop() {
            let node: &Node = &self.nodes[i];
            if !node.around.meets(wanted) {
                continue;
            }
            if node.count == 0 {
                waiting.extend([node.from, i + 1]);
                continue;
            }
            for &number in &self.order[node.from..node.from + node.count] {
                if self.boxes[number as usize].meets(wanted) && !found(number) {
                    return;
                }
            }
        }
    }

    /// All pairs of boxes that touch, the smaller number first, in rising order.
    pub fn pairs(&self) -> Vec<(u32, u32)> {
        let mut pairs = Vec::new();
        for (i, own) in self.boxes.iter().enumerate() {
            let i = i as u32;
            let from = pairs.len();
            self.each(own, |other| {
                if other > i {
                    pairs.push((i, other));
                }
                true
            });
            pairs[from..].sort_unstable();
        }
        pairs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pairs_are_those_that_a_look_at_all_of_them_finds() {
        let boxes: Vec<Box3> = (0..200i32)
            .map(|i| {
                let low = [f64::from(i * 37 % 101), f64::from(i * 53 % 89), f64::from(i * 71 % 97)];
                Box3 { low, high: low.map(|x| x + f64::from(i % 23)) }
            })
            .collect();
        let mut all = Vec::new();
        for i in 0..200 {
            all.extend((i + 1..200).filter(|&j| boxes[i].meets(&boxes[j])).map(|j| (i as u32, j as u32)));
        }
        assert!(!all.is_empty());
        assert_eq!(Tree::new(boxes).pairs(), all);
        assert!(Tree::new(Vec::new()).pairs().is_empty());
    }
}
