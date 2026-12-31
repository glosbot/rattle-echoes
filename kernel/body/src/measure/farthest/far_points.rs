// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points in a tree of boxes, which finds the farthest one from a place.

use crate::measure::Bounds;
use num::Vec3;

const LEAF: usize = 8;

pub(super) struct Points {
    points: Vec<Vec3>,
    nodes: Vec<Node>,
}

struct Node {
    bounds: Bounds,
    start: usize,
    end: usize,
    /// The second half; the first one is the next node. 0 for a leaf.
    other: usize,
}

impl Points {
    pub fn new(mut points: Vec<Vec3>) -> Points {
        let mut nodes = Vec::new();
        split(&mut points, 0, &mut nodes);
        Points { points, nodes }
    }

    pub fn point(&self, at: usize) -> Vec3 {
        self.points[at]
    }

    /// The farthest point from `p` that is at least `least` away, with its distance.
    pub fn farthest(&self, p: Vec3, least: f64) -> Option<(f64, Vec3)> {
        let mut best = (least * least, None);
        self.search(0, p, &mut best);
        best.1.map(|q| (best.0.sqrt(), q))
    }

    fn search(&self, node: usize, p: Vec3, best: &mut (f64, Option<Vec3>)) {
        let here = &self.nodes[node];
        if most(here.bounds, Bounds { min: p, max: p }) < best.0 {
            return;
        }
        if here.other == 0 {
            for &q in &self.points[here.start..here.end] {
                let d = (q - p).dot(q - p);
                if d >= best.0 {
                    *best = (d, Some(q));
                }
            }
            return;
        }
        let halves = [node + 1, here.other];
        let reach = halves.map(|n| most(self.nodes[n].bounds, Bounds { min: p, max: p }));
        let order = if reach[0] >= reach[1] { halves } else { [halves[1], halves[0]] };
        for n in order {
            self.search(n, p, best);
        }
    }

    /// The points, or where there are more than `limit`, of each small cube of a grid the one farthest from `from`.
    pub fn thinned(&self, limit: usize, from: Vec3) -> Vec<Vec3> {
        if self.points.len() <= limit {
            return self.points.clone();
        }
        let size = self.nodes[0].bounds.size();
        // A surface of this box passes through about this many cubes.
        let cube = (2.0 * (size.x * size.y + size.y * size.z + size.z * size.x) / limit as f64).sqrt();
        let key = |p: Vec3| [p.x, p.y, p.z].map(|c| (c / cube).floor() as i64);
        let far = |p: Vec3| (p - from).dot(p - from);
        let mut keyed: Vec<([i64; 3], usize)> = self.points.iter().enumerate().map(|(i, &p)| (key(p), i)).collect();
        keyed.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0).then(far(self.points[b.1]).total_cmp(&far(self.points[a.1]))).then(a.1.cmp(&b.1))
        });
        keyed.dedup_by_key(|entry| entry.0);
        keyed.into_iter().map(|(_, i)| self.points[i]).collect()
    }

    pub fn middle(&self) -> Vec3 {
        self.nodes[0].bounds.middle()
    }
}

/// The square of the largest distance between a point of one box and a point of the other.
fn most(a: Bounds, b: Bounds) -> f64 {
    let x = (a.max.x - b.min.x).max(b.max.x - a.min.x);
    let y = (a.max.y - b.min.y).max(b.max.y - a.min.y);
    let z = (a.max.z - b.min.z).max(b.max.z - a.min.z);
    x * x + y * y + z * z
}

fn split(points: &mut [Vec3], start: usize, nodes: &mut Vec<Node>) {
    let bounds = Bounds::of(points);
    let this = nodes.len();
    nodes.push(Node { bounds, start, end: start + points.len(), other: 0 });
    if points.len() <= LEAF {
        return;
    }
    let size = bounds.size();
    let half = points.len() / 2;
    let key = |p: &Vec3| [p.x, p.y, p.z];
    let axis = if size.x >= size.y && size.x >= size.z {
        0
    } else if size.y >= size.z {
        1
    } else {
        2
    };
    points.select_nth_unstable_by(half, |a, b| {
        let (a, b) = (key(a), key(b));
        let rest = |p: [f64; 3]| [p[axis], p[0], p[1], p[2]];
        let (a, b) = (rest(a), rest(b));
        a.iter().zip(&b).fold(std::cmp::Ordering::Equal, |order, (x, y)| order.then(x.total_cmp(y)))
    });
    let (left, right) = points.split_at_mut(half);
    split(left, start, nodes);
    nodes[this].other = nodes.len();
    split(right, start + half, nodes);
}
