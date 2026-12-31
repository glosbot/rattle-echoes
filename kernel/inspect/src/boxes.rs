// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The triangles of a body in a tree of boxes, for rays and for places near a point.

use body::Mesh;
use num::Vec3;
use std::collections::BTreeMap;

/// So many triangles stay together at the most.
const LEAF: usize = 4;
/// A ray through the side of a triangle belongs to it, up to this part of its size: so none slips through between two.
const SIDE: f64 = 1e-9;

pub(crate) struct Boxes {
    nodes: Vec<Node>,
    /// In the order of the leaves, each with its number in the mesh.
    triangles: Vec<(u32, [Vec3; 3])>,
}

struct Node {
    low: Vec3,
    high: Vec3,
    /// A leaf holds `count` triangles from `start` on. Otherwise `count` is 0, and its halves are the next node and the
    /// node `start`.
    start: u32,
    count: u32,
}

fn square(v: Vec3) -> f64 {
    v.dot(v)
}

pub(crate) fn lower(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}

pub(crate) fn upper(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}

impl Boxes {
    pub fn new(mesh: &Mesh) -> Boxes {
        let corners = |t: &[u32; 3]| t.map(|i| mesh.points[i as usize]);
        let mut triangles: Vec<_> = (0..).zip(&mesh.triangles).map(|(number, t)| (number, corners(t))).collect();
        let mut nodes = Vec::with_capacity(triangles.len());
        split(&mut triangles, 0, &mut nodes);
        Boxes { nodes, triangles }
    }

    /// The first triangle that a ray meets behind `from` and before `to`, and how far away it is.
    pub fn first(&self, origin: Vec3, way: Vec3, from: f64, to: f64) -> Option<(f64, u32)> {
        let mut best = None;
        let mut end = to;
        let mut open = vec![0usize];
        while let Some(number) = open.pop() {
            let node = &self.nodes[number];
            if !node.is_met(origin, way, from, end, 0.0) {
                continue;
            }
            if node.count == 0 {
                open.extend([node.start as usize, number + 1]);
                continue;
            }
            for (number, corners) in self.own(node) {
                if let Some(t) = met(corners, origin, way).filter(|t| *t > from && *t < end) {
                    (best, end) = (Some((t, *number)), t);
                }
            }
        }
        best
    }

    /// The numbers of the triangles to which a ray comes as close as `room` between two places of it.
    pub fn along(&self, origin: Vec3, way: Vec3, [from, to]: [f64; 2], room: f64) -> Vec<u32> {
        let mut found = Vec::new();
        let mut open = vec![0usize];
        while let Some(number) = open.pop() {
            let node = &self.nodes[number];
            if !node.is_met(origin, way, from - room, to + room, room) {
                continue;
            }
            if node.count == 0 {
                open.extend([node.start as usize, number + 1]);
                continue;
            }
            found.extend(self.own(node).iter().filter(|own| beside(&own.1, origin, way) <= room).map(|own| own.0));
        }
        found
    }

    /// The numbers of all triangles as close as `room` to a stretch of a line, and of a few that are farther away.
    pub fn near_stretch(&self, [p, q]: [Vec3; 2], room: f64) -> Vec<u32> {
        let (long, mut found, mut open) = (q - p, Vec::new(), vec![0usize]);
        let size = long.dot(long);
        while let Some(number) = open.pop() {
            let node = &self.nodes[number];
            let middle = (node.low + node.high) * 0.5;
            let part = if size > 0.0 { ((middle - p).dot(long) / size).clamp(0.0, 1.0) } else { 0.0 };
            // The ball around the box is farther away.
            if (middle - p - long * part).length() > (room + (node.high - middle).length()) * (1.0 + 1e-12) {
                continue;
            }
            if node.count == 0 {
                open.extend([node.start as usize, number + 1]);
            } else {
                found.extend(self.own(node).iter().map(|own| own.0));
            }
        }
        found
    }

    /// The numbers of the triangles that a ray passes as close as `room` without going through them, between two places
    /// of it: what lies there may still be met by the exact surface.
    pub fn missed(&self, origin: Vec3, way: Vec3, [from, to]: [f64; 2], room: f64) -> Vec<u32> {
        let mut found = Vec::new();
        let mut open = vec![0usize];
        while let Some(number) = open.pop() {
            let node = &self.nodes[number];
            if !node.is_met(origin, way, from - room, to + room, room) {
                continue;
            }
            if node.count == 0 {
                open.extend([node.start as usize, number + 1]);
                continue;
            }
            for (number, corners) in self.own(node) {
                let [a, b, c] = corners.map(|p| (p - origin).dot(way));
                let between = a.min(b).min(c) < to && a.max(b).max(c) > from - room;
                if between && met(corners, origin, way).is_none() && beside(corners, origin, way) <= room {
                    found.push(*number);
                }
            }
        }
        found
    }

    /// The numbers of the triangles that come as close to a point as this.
    pub fn near(&self, p: Vec3, distance: f64) -> Vec<u32> {
        let mut found = Vec::new();
        let mut open = vec![0usize];
        let most = distance * distance;
        while let Some(number) = open.pop() {
            let node = &self.nodes[number];
            if node.away(p) > most {
                continue;
            }
            if node.count == 0 {
                open.extend([node.start as usize, number + 1]);
                continue;
            }
            let is_near = |own: &&(u32, [Vec3; 3])| square(nearest_on(&own.1, p) - p) <= most;
            found.extend(self.own(node).iter().filter(is_near).map(|own| own.0));
        }
        found
    }

    /// For each face that comes as close to a point as `distance`, the nearest place on its facets, in the order of the
    /// faces. `owner` has the face of every triangle.
    pub fn nearest_of_each(&self, p: Vec3, distance: f64, owner: &[u32]) -> BTreeMap<u32, Vec3> {
        let mut found: BTreeMap<u32, (f64, Vec3)> = BTreeMap::new();
        let mut open = vec![0usize];
        // Squares are compared: they keep the order, and a length is the dearest part of these loops.
        let most = distance * distance;
        while let Some(number) = open.pop() {
            let node = &self.nodes[number];
            if node.away(p) > most {
                continue;
            }
            if node.count == 0 {
                open.extend([node.start as usize, number + 1]);
                continue;
            }
            for (number, corners) in self.own(node) {
                let point = nearest_on(corners, p);
                let away = square(point - p);
                if away <= most {
                    let best = found.entry(owner[*number as usize]).or_insert((away, point));
                    if away < best.0 {
                        *best = (away, point);
                    }
                }
            }
        }
        found.into_iter().map(|(face, (_, point))| (face, point)).collect()
    }

    fn own(&self, node: &Node) -> &[(u32, [Vec3; 3])] {
        &self.triangles[node.start as usize..(node.start + node.count) as usize]
    }
}

impl Node {
    fn is_met(&self, origin: Vec3, way: Vec3, from: f64, to: f64, room: f64) -> bool {
        let (mut from, mut to) = (from, to);
        let axes = [
            (origin.x, way.x, self.low.x, self.high.x),
            (origin.y, way.y, self.low.y, self.high.y),
            (origin.z, way.z, self.low.z, self.high.z),
        ];
        for (at, along, low, high) in axes {
            // A little more than the box, because the numbers are rounded
            let more = room + 1e-12 * (at.abs() + low.abs().max(high.abs()));
            let (low, high) = (low - more, high + more);
            if along == 0.0 {
                if at < low || at > high {
                    return false;
                }
                continue;
            }
            let (a, b) = ((low - at) / along, (high - at) / along);
            from = from.max(a.min(b));
            to = to.min(a.max(b));
        }
        from <= to + 1e-12 * to.abs()
    }

    /// The square of how far a point is from the box.
    fn away(&self, p: Vec3) -> f64 {
        square(upper(upper(self.low - p, p - self.high), Vec3::ZERO))
    }
}

fn split(items: &mut [(u32, [Vec3; 3])], start: usize, nodes: &mut Vec<Node>) {
    let none = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let middle = |corners: &[Vec3; 3]| corners[0] + corners[1] + corners[2];
    let (mut low, mut high, mut least, mut most) = (none, -none, none, -none);
    for (_, corners) in items.iter() {
        for &p in corners {
            (low, high) = (lower(low, p), upper(high, p));
        }
        let m = middle(corners);
        (least, most) = (lower(least, m), upper(most, m));
    }
    let this = nodes.len();
    nodes.push(Node { low, high, start: start as u32, count: items.len() as u32 });
    if items.len() <= LEAF {
        return;
    }
    let spread = most - least;
    let along = move |p: Vec3| {
        if spread.x >= spread.y && spread.x >= spread.z {
            p.x
        } else if spread.y >= spread.z {
            p.y
        } else {
            p.z
        }
    };
    let half = items.len() / 2;
    // Equal ones are told apart by their number, so that each half is always the same set.
    items.select_nth_unstable_by(half, |a, b| along(middle(&a.1)).total_cmp(&along(middle(&b.1))).then(a.0.cmp(&b.0)));
    let (left, right) = items.split_at_mut(half);
    split(left, start, nodes);
    (nodes[this].start, nodes[this].count) = (nodes.len() as u32, 0);
    split(right, start + half, nodes);
}

/// Where a line goes through a triangle, after Möller and Trumbore (1997).
fn met([a, b, c]: &[Vec3; 3], origin: Vec3, way: Vec3) -> Option<f64> {
    let (one, two) = (*b - *a, *c - *a);
    let across = way.cross(two);
    let size = one.dot(across);
    if size == 0.0 {
        return None;
    }
    let to = origin - *a;
    let u = to.dot(across) / size;
    let around = to.cross(one);
    let v = way.dot(around) / size;
    let is_in = u >= -SIDE && v >= -SIDE && u + v <= 1.0 + SIDE;
    is_in.then(|| two.dot(around) / size)
}

/// How close a line without ends comes to a triangle: seen along the line, how far its point lies from the shadow.
fn beside(corners: &[Vec3; 3], origin: Vec3, way: Vec3) -> f64 {
    let flat = corners.map(|p| (p - origin) - way * (p - origin).dot(way));
    nearest_on(&flat, Vec3::ZERO).length()
}

/// The nearest point of a triangle, also of one that is only a line or a point.
pub(crate) fn nearest_on(&[a, b, c]: &[Vec3; 3], p: Vec3) -> Vec3 {
    let normal = (b - a).cross(c - a);
    let size = normal.dot(normal);
    let area = |a: Vec3, b: Vec3| (b - a).cross(p - a).dot(normal);
    let (wc, wa, wb) = (area(a, b), area(b, c), area(c, a));
    if size > 0.0 && wa >= 0.0 && wb >= 0.0 && wc >= 0.0 {
        let sum = wa + wb + wc;
        if sum > 0.0 {
            return a * (wa / sum) + b * (wb / sum) + c * (wc / sum);
        }
    }
    let on = |a: Vec3, b: Vec3| {
        let along = b - a;
        let size = along.dot(along);
        if size > 0.0 { a + along * ((p - a).dot(along) / size).clamp(0.0, 1.0) } else { a }
    };
    let away = |q: Vec3| square(q - p);
    let [mut best, two, three] = [on(a, b), on(b, c), on(c, a)];
    for other in [two, three] {
        if away(other) < away(best) {
            best = other;
        }
    }
    best
}
