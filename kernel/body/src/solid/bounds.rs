// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Boxes around things, and a tree of them that finds the ones near a place.

use num::Vec3;

/// A box with sides along the axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub low: Vec3,
    pub high: Vec3,
}

impl Bounds {
    pub const NOTHING: Bounds = Bounds {
        low: Vec3 { x: f64::INFINITY, y: f64::INFINITY, z: f64::INFINITY },
        high: Vec3 { x: f64::NEG_INFINITY, y: f64::NEG_INFINITY, z: f64::NEG_INFINITY },
    };

    pub fn of(points: &[Vec3]) -> Bounds {
        let mut bounds = Bounds::NOTHING;
        for &p in points {
            bounds.add(p);
        }
        bounds
    }

    pub fn add(&mut self, p: Vec3) {
        self.low = Vec3::new(self.low.x.min(p.x), self.low.y.min(p.y), self.low.z.min(p.z));
        self.high = Vec3::new(self.high.x.max(p.x), self.high.y.max(p.y), self.high.z.max(p.z));
    }

    pub fn grown(&self, by: f64) -> Bounds {
        let by = Vec3::new(by, by, by);
        Bounds { low: self.low - by, high: self.high + by }
    }

    pub fn meets(&self, other: &Bounds) -> bool {
        self.low.x <= other.high.x
            && other.low.x <= self.high.x
            && self.low.y <= other.high.y
            && other.low.y <= self.high.y
            && self.low.z <= other.high.z
            && other.low.z <= self.high.z
    }

    pub fn holds(&self, p: Vec3) -> bool {
        self.meets(&Bounds { low: p, high: p })
    }

    fn joined(&self, other: &Bounds) -> Bounds {
        let mut bounds = *self;
        bounds.add(other.low);
        bounds.add(other.high);
        bounds
    }

    fn middle(&self) -> [f64; 3] {
        [self.low.x + self.high.x, self.low.y + self.high.y, self.low.z + self.high.z]
    }
}

/// Finds the boxes that meet a given one. Same boxes, same order of the answers.
pub struct Tree {
    nodes: Vec<Node>,
    items: Vec<(u32, Bounds)>,
}

/// The first half of a node follows it directly, the second one starts at `second`. A leaf has items instead.
struct Node {
    bounds: Bounds,
    second: u32,
    first_item: u32,
    count: u32,
}

const LEAF: usize = 4;

impl Tree {
    /// Each item is a number of the caller's and its box.
    pub fn new(items: Vec<(u32, Bounds)>) -> Tree {
        let mut tree = Tree { nodes: Vec::with_capacity(items.len()), items };
        if !tree.items.is_empty() {
            tree.build(0, tree.items.len());
        }
        tree
    }

    fn build(&mut self, start: usize, end: usize) {
        let mut bounds = Bounds::NOTHING;
        let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for (_, item) in &self.items[start..end] {
            bounds = bounds.joined(item);
            let middle = item.middle();
            for axis in 0..3 {
                low[axis] = low[axis].min(middle[axis]);
                high[axis] = high[axis].max(middle[axis]);
            }
        }
        let node = self.nodes.len();
        let count = end - start;
        self.nodes.push(Node { bounds, second: 0, first_item: start as u32, count: count as u32 });
        if count <= LEAF {
            return;
        }
        let wide = [high[0] - low[0], high[1] - low[1], high[2] - low[2]];
        let axis = if wide[0] >= wide[1] && wide[0] >= wide[2] {
            0
        } else if wide[1] >= wide[2] {
            1
        } else {
            2
        };
        let half = count / 2;
        self.items[start..end].select_nth_unstable_by(half, |(i, a), (j, b)| {
            a.middle()[axis].total_cmp(&b.middle()[axis]).then_with(|| i.cmp(j))
        });
        self.nodes[node].count = 0;
        self.build(start, start + half);
        self.nodes[node].second = self.nodes.len() as u32;
        self.build(start + half, end);
    }

    /// Adds the numbers of all items whose box meets `place` to `found`.
    pub fn find(&self, place: &Bounds, found: &mut Vec<u32>) {
        self.each(place, |item| {
            found.push(item);
            true
        });
    }

    /// Does the box of any item meet `place`?
    pub fn has(&self, place: &Bounds) -> bool {
        let mut none = true;
        self.each(place, |_| {
            none = false;
            false
        });
        !none
    }

    /// Hands on the numbers of the items whose box meets `place`, until the answer is no.
    fn each(&self, place: &Bounds, mut more: impl FnMut(u32) -> bool) {
        // Each half has half of the items, so there are never more halves waiting than a number of items has bits.
        let mut waiting = [0u32; 64];
        let mut count = usize::from(!self.nodes.is_empty());
        while count > 0 {
            count -= 1;
            let at = waiting[count];
            let node = &self.nodes[at as usize];
            if !node.bounds.meets(place) {
                continue;
            }
            if node.count == 0 {
                waiting[count] = node.second;
                waiting[count + 1] = at + 1;
                count += 2;
                continue;
            }
            let first = node.first_item as usize;
            for (item, bounds) in &self.items[first..first + node.count as usize] {
                if bounds.meets(place) && !more(*item) {
                    return;
                }
            }
        }
    }
}
