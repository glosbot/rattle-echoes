// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which parts of a side lie behind triangles.
//!
//! On the drawing the place along a side is a number from 0 to 1, and so are the four conditions under which one
//! triangle hides it there linear in that number: inside of the three sides of the triangle, and below its plane and its
//! nearest corner. Each cuts off a part of the line from one end, what remains is one interval. A tree of boxes over the
//! triangles names those that can hide anything.

use super::QuickBody;
use num::Vec3;

/// So many triangles make a leaf of the tree.
const LEAF: usize = 8;

/// A hidden part shorter than this on the drawing, in millimetres, is left out, and a visible gap as short is closed:
/// facets that fold back at an outline, and rounding where one triangle ends and the next begins, leave such splinters.
/// A pen is 0.25 mm wide.
const SPLINTER: f64 = 1e-3;

/// A triangle that can hide something, on the drawing, counter-clockwise.
struct Cover {
    corners: [Vec3; 3],
    /// Its depth rises by so much per millimetre along x and y.
    slope: [f64; 2],
    low: [f64; 2],
    high: [f64; 2],
    /// The depth of its nearest corner.
    near: f64,
    body: usize,
    points: [u32; 3],
}

struct Node {
    low: [f64; 2],
    high: [f64; 2],
    near: f64,
    /// A leaf: its covers. Otherwise the two halves follow at `first`.
    from: usize,
    to: usize,
    first: usize,
}

pub(super) struct Hider {
    covers: Vec<Cover>,
    nodes: Vec<Node>,
    tolerance: f64,
}

impl Hider {
    pub(super) fn new(bodies: &[QuickBody], carried: &[Vec<Vec3>], tolerance: f64) -> Hider {
        let mut covers = Vec::new();
        for (number, (body, points)) in bodies.iter().zip(carried).enumerate() {
            for t in &body.triangles {
                covers.extend(cover(t.map(|i| points[i as usize]), tolerance, number, *t));
            }
        }
        let mut hider = Hider { covers, nodes: Vec::new(), tolerance };
        if !hider.covers.is_empty() {
            hider.nodes.push(hider.node(0, hider.covers.len()));
            hider.divide();
        }
        hider
    }

    fn node(&self, from: usize, to: usize) -> Node {
        let mut node = Node { low: [f64::MAX; 2], high: [f64::MIN; 2], near: f64::MIN, from, to, first: 0 };
        for cover in &self.covers[from..to] {
            for k in 0..2 {
                node.low[k] = node.low[k].min(cover.low[k]);
                node.high[k] = node.high[k].max(cover.high[k]);
            }
            node.near = node.near.max(cover.near);
        }
        node
    }

    /// Halves every leaf that is too full across its longer side.
    fn divide(&mut self) {
        let mut at = 0;
        while at < self.nodes.len() {
            let Node { low, high, from, to, .. } = self.nodes[at];
            if to - from > LEAF {
                let k = usize::from(high[1] - low[1] > high[0] - low[0]);
                let middle = (to - from) / 2;
                let key = |c: &Cover| c.low[k] + c.high[k];
                self.covers[from..to].select_nth_unstable_by(middle, |a, b| key(a).total_cmp(&key(b)));
                self.nodes[at].first = self.nodes.len();
                let halves = [self.node(from, from + middle), self.node(from + middle, to)];
                self.nodes.extend(halves);
            }
            at += 1;
        }
    }

    /// The parts of the side from `ends[0]` to `ends[1]` of a body, rising, each with "nothing lies before it". The
    /// triangles that have the side do not hide it.
    pub(super) fn split(&self, body: usize, points: [u32; 2], ends: [Vec3; 2]) -> Vec<(f64, f64, bool)> {
        let [a, b] = ends;
        let length = (b.x - a.x).hypot(b.y - a.y);
        let low = [a.x.min(b.x), a.y.min(b.y)];
        let high = [a.x.max(b.x), a.y.max(b.y)];
        let farthest = a.z.min(b.z);
        let e = self.tolerance;
        let mut found: Vec<(f64, f64)> = Vec::new();
        let mut open = if self.nodes.is_empty() { Vec::new() } else { vec![0] };
        while let Some(at) = open.pop() {
            let node = &self.nodes[at];
            let apart = (0..2).any(|k| node.low[k] > high[k] + e || node.high[k] < low[k] - e);
            if apart || node.near <= farthest + e || beside(a, b, node, e * length) {
                continue;
            }
            if node.first != 0 {
                open.extend([node.first, node.first + 1]);
                continue;
            }
            for cover in &self.covers[node.from..node.to] {
                let own = cover.body == body && points.iter().all(|p| cover.points.contains(p));
                if !own && let Some(part) = hidden(cover, a, b, e) {
                    found.push(part);
                }
            }
        }
        parts(found, (SPLINTER / length).min(0.5))
    }
}

/// Whether a box lies wholly on one side of the line through a side.
fn beside(a: Vec3, b: Vec3, node: &Node, least: f64) -> bool {
    let (x, y) = (b.x - a.x, b.y - a.y);
    let turn = |px: f64, py: f64| x * (py - a.y) - y * (px - a.x);
    let turns = [
        turn(node.low[0], node.low[1]),
        turn(node.high[0], node.low[1]),
        turn(node.low[0], node.high[1]),
        turn(node.high[0], node.high[1]),
    ];
    turns.iter().all(|&t| t > least) || turns.iter().all(|&t| t < -least)
}

/// The triangle as a cover, `None` when it is seen from its side.
fn cover(mut corners: [Vec3; 3], tolerance: f64, body: usize, points: [u32; 3]) -> Option<Cover> {
    let [a, b, c] = corners;
    let (ux, uy, vx, vy) = (b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y);
    let area = ux * vy - uy * vx;
    let long = [ux.hypot(uy), vx.hypot(vy), (c.x - b.x).hypot(c.y - b.y)].into_iter().fold(0.0, f64::max);
    if area.abs() <= tolerance * long {
        return None;
    }
    let (du, dv) = (b.z - a.z, c.z - a.z);
    let slope = [(du * vy - dv * uy) / area, (dv * ux - du * vx) / area];
    if area < 0.0 {
        corners.swap(1, 2);
    }
    let along = |f: fn(f64, f64) -> f64| [f(f(a.x, b.x), c.x), f(f(a.y, b.y), c.y)];
    let near = a.z.max(b.z).max(c.z);
    Some(Cover { corners, slope, low: along(f64::min), high: along(f64::max), near, body, points })
}

/// The interval of the side from `a` to `b` that the triangle hides.
fn hidden(cover: &Cover, a: Vec3, b: Vec3, e: f64) -> Option<(f64, f64)> {
    let mut range = (0.0f64, 1.0f64);
    // Keeps the places where a value that is `at_a` at the start and `at_b` at the end is above 0
    let mut keep = |at_a: f64, at_b: f64| {
        match (at_a > 0.0, at_b > 0.0) {
            (true, true) => {}
            (false, false) => return false,
            (true, false) => range.1 = range.1.min(at_a / (at_a - at_b)),
            (false, true) => range.0 = range.0.max(at_a / (at_a - at_b)),
        }
        range.0 < range.1
    };
    // Nearer than the side: below the nearest corner, and below the plane
    let [first, ..] = cover.corners;
    let plane = |p: Vec3| first.z + cover.slope[0] * (p.x - first.x) + cover.slope[1] * (p.y - first.y);
    if !keep(cover.near - a.z - e, cover.near - b.z - e) || !keep(plane(a) - a.z - e, plane(b) - b.z - e) {
        return None;
    }
    // Inside of the three sides, a tolerance wide: what runs along a side of the triangle is under it
    for k in 0..3 {
        let (p, q) = (cover.corners[k], cover.corners[(k + 1) % 3]);
        let (x, y) = (q.x - p.x, q.y - p.y);
        let width = e * x.hypot(y);
        let inside = |s: Vec3| x * (s.y - p.y) - y * (s.x - p.x) + width;
        if !keep(inside(a), inside(b)) {
            return None;
        }
    }
    Some(range)
}

/// The union of the hidden intervals, and the visible parts between them.
fn parts(mut hidden: Vec<(f64, f64)>, splinter: f64) -> Vec<(f64, f64, bool)> {
    hidden.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (from, to) in hidden {
        match merged.last_mut() {
            Some(last) if from <= last.1 + splinter => last.1 = last.1.max(to),
            _ => merged.push((from, to)),
        }
    }
    let mut found = Vec::new();
    let mut done = 0.0;
    for (from, to) in merged {
        let from = if from <= splinter { 0.0 } else { from };
        let to = if to >= 1.0 - splinter { 1.0 } else { to };
        if to - from <= splinter {
            continue;
        }
        if from > done {
            found.push((done, from, true));
        }
        found.push((from, to, false));
        done = to;
    }
    if done < 1.0 {
        found.push((done, 1.0, true));
    }
    found
}
