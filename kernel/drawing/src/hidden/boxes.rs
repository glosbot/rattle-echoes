// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Boxes on the drawing in a tree, to find quickly which of them meet a place.

use num::Vec2;

/// So many boxes at most lie in one leaf.
const LEAF: usize = 6;

/// A box: its lower left and its upper right corner.
pub(super) type Box2 = [Vec2; 2];

/// The box around points.
pub(super) fn around(points: impl IntoIterator<Item = Vec2>) -> Box2 {
    let mut found = [Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN)];
    for p in points {
        found =
            [Vec2::new(found[0].x.min(p.x), found[0].y.min(p.y)), Vec2::new(found[1].x.max(p.x), found[1].y.max(p.y))];
    }
    found
}

fn meet(a: &Box2, b: &Box2) -> bool {
    a[0].x <= b[1].x && b[0].x <= a[1].x && a[0].y <= b[1].y && b[0].y <= a[1].y
}

struct Node {
    space: Box2,
    /// The children, or for a leaf the first and the last of its places in `order`.
    parts: [u32; 2],
    is_leaf: bool,
}

/// The boxes, sorted into a tree.
pub(super) struct Boxes {
    boxes: Vec<Box2>,
    order: Vec<u32>,
    nodes: Vec<Node>,
}

impl Boxes {
    pub fn new(boxes: Vec<Box2>) -> Boxes {
        let mut order: Vec<u32> = (0..boxes.len() as u32).collect();
        let mut nodes = Vec::new();
        // The node, and which part of `order` it holds. Its number is that of its place in `nodes`.
        let mut waiting = vec![(0usize, 0usize, boxes.len())];
        nodes.push(Node { space: around([]), parts: [0; 2], is_leaf: true });
        while let Some((number, from, to)) = waiting.pop() {
            let own = &mut order[from..to];
            let space = around(own.iter().flat_map(|&i| boxes[i as usize]));
            if own.len() <= LEAF {
                nodes[number] = Node { space, parts: [from as u32, to as u32], is_leaf: true };
                continue;
            }
            let wide = space[1].x - space[0].x >= space[1].y - space[0].y;
            let middle = |i: u32| {
                let [low, high] = boxes[i as usize];
                if wide { low.x + high.x } else { low.y + high.y }
            };
            let half = own.len() / 2;
            own.select_nth_unstable_by(half, |a, b| middle(*a).total_cmp(&middle(*b)).then(a.cmp(b)));
            let first = nodes.len();
            for (at, part) in [(first, (from, from + half)), (first + 1, (from + half, to))] {
                nodes.push(Node { space: around([]), parts: [0; 2], is_leaf: true });
                waiting.push((at, part.0, part.1));
            }
            nodes[number] = Node { space, parts: [first as u32, first as u32 + 1], is_leaf: false };
        }
        Boxes { boxes, order, nodes }
    }

    /// Calls `visit` with the number of each box that meets this one, until it says that it has seen enough.
    pub fn visit(&self, space: &Box2, mut visit: impl FnMut(usize) -> bool) {
        let mut waiting = vec![0usize];
        while let Some(number) = waiting.pop() {
            let node = &self.nodes[number];
            if !meet(&node.space, space) {
                continue;
            }
            if !node.is_leaf {
                waiting.extend(node.parts.map(|part| part as usize));
                continue;
            }
            for &i in &self.order[node.parts[0] as usize..node.parts[1] as usize] {
                if meet(&self.boxes[i as usize], space) && visit(i as usize) {
                    return;
                }
            }
        }
    }

    /// The numbers of the boxes that meet this one, rising.
    pub fn meeting(&self, space: &Box2) -> Vec<usize> {
        let mut found = Vec::new();
        self.visit(space, |i| {
            found.push(i);
            false
        });
        found.sort_unstable();
        found
    }
}
