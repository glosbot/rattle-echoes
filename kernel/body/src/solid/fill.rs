// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fills flat areas with triangles that use every border exactly as it is given.

use super::meet::Groups;
use num::{Vec2, side_of_line};
use std::cmp::Ordering::{Equal, Greater, Less};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

/// A piece of border between two points. The area lies to its left, `count` times; a negative count is a border that
/// runs the other way. With 0 it is a wall inside: the triangles on both sides have it as an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub from: u32,
    pub to: u32,
    pub count: i32,
}

/// Counter-clockwise triangles, and how often each is covered. Never 0.
type Triangles = Vec<([u32; 3], i32)>;

/// At every point as many borders must arrive as leave, counted with `count`. Each pair of points has one border.
///
/// If borders cross each other, the triangles still use every border exactly, but some of them overlap, only near the
/// borders that cross. Then the answer is false.
pub fn fill_or_overlap(points: &[Vec2], borders: &[Border]) -> (Triangles, bool) {
    if let [a, b, c] = borders
        && let Some(t) = single(a, b, c)
    {
        let turned = side_of_line(points[t[0] as usize], points[t[1] as usize], points[t[2] as usize]) == Less;
        return (vec![if turned { ([t[0], t[2], t[1]], -1) } else { (t, 1) }], true);
    }
    let mut net = Net::new(points);
    let mut clean = true;
    for i in order(points) {
        clean &= net.insert(i);
    }
    let mut left = Vec::new();
    for border in borders {
        if !net.fix(border) {
            left.push(*border);
        }
    }
    clean &= left.is_empty();
    net.go_around(&left);
    net.improve();
    let (mut triangles, fits) = net.covered();
    clean &= fits;
    if !clean {
        close(&mut triangles, borders);
    }
    (triangles, clean)
}

/// The triangle that three borders enclose once.
fn single(a: &Border, b: &Border, c: &Border) -> Option<[u32; 3]> {
    let way = |border: &Border| match border.count {
        1 => Some((border.from, border.to)),
        -1 => Some((border.to, border.from)),
        _ => None,
    };
    let (a, b, c) = (way(a)?, way(b)?, way(c)?);
    let (b, c) = if b.0 == a.1 { (b, c) } else { (c, b) };
    if a.1 == b.0 && b.1 == c.0 && c.1 == a.0 { Some([a.0, b.0, c.0]) } else { None }
}

/// Neighbours come soon after each other, so that the search for the next place is short.
fn order(points: &[Vec2]) -> Vec<u32> {
    let mut order: Vec<u32> = (0..points.len() as u32).collect();
    if points.len() < 32 {
        return order;
    }
    let (low, size) = frame(points);
    let rows = (points.len() as f64 / 4.0).sqrt().ceil();
    let place = |p: Vec2| {
        let row = ((p.y - low.y) / size * rows).floor();
        let x = if row as i64 % 2 == 0 { p.x } else { -p.x };
        (row, x)
    };
    order.sort_by(|&i, &j| {
        let (a, b) = (place(points[i as usize]), place(points[j as usize]));
        a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)).then_with(|| i.cmp(&j))
    });
    order
}

/// The lowest x and y, and the larger side of the box around the points.
fn frame(points: &[Vec2]) -> (Vec2, f64) {
    let mut low = Vec2::new(f64::INFINITY, f64::INFINITY);
    let mut high = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in points {
        low = Vec2::new(low.x.min(p.x), low.y.min(p.y));
        high = Vec2::new(high.x.max(p.x), high.y.max(p.y));
    }
    let size = (high.x - low.x).max(high.y - low.y);
    (low, if size > 0.0 { size } else { 1.0 })
}

const NONE: u32 = u32::MAX;

/// Edge k runs from corner k to corner k + 1.
#[derive(Clone, Copy)]
struct Triangle {
    corners: [u32; 3],
    /// The triangle behind each edge.
    next: [u32; 3],
    /// The border on each edge, counted in the direction of the edge.
    border: [Option<i32>; 3],
}

/// Triangles that cover everything around the points. The last three points are far outside.
struct Net {
    points: Vec<Vec2>,
    triangles: Vec<Triangle>,
    /// One triangle of each point.
    of: Vec<u32>,
    last: u32,
}

impl Net {
    fn new(points: &[Vec2]) -> Net {
        let (low, size) = frame(points);
        let n = points.len() as u32;
        let mut all = points.to_vec();
        all.push(Vec2::new(low.x - 40.0 * size, low.y - 30.0 * size));
        all.push(Vec2::new(low.x + 41.0 * size, low.y - 30.0 * size));
        all.push(Vec2::new(low.x + 0.5 * size, low.y + 50.0 * size));
        let mut triangles = Vec::with_capacity(2 * points.len() + 1);
        triangles.push(Triangle { corners: [n, n + 1, n + 2], next: [NONE; 3], border: [None; 3] });
        let mut of = vec![NONE; all.len()];
        for i in n..n + 3 {
            of[i as usize] = 0;
        }
        Net { points: all, triangles, of, last: 0 }
    }

    fn side(&self, a: u32, b: u32, c: u32) -> std::cmp::Ordering {
        side_of_line(self.points[a as usize], self.points[b as usize], self.points[c as usize])
    }

    fn at(&self, t: u32) -> &Triangle {
        &self.triangles[t as usize]
    }

    /// Tells the triangle behind the edge from `from` to `to` of triangle `t` that `t` is its neighbour there.
    fn link(&mut self, t: u32, k: usize) {
        let Triangle { corners, next, .. } = self.triangles[t as usize];
        if next[k] != NONE {
            let other = &mut self.triangles[next[k] as usize];
            for j in 0..3 {
                if other.corners[j] == corners[(k + 1) % 3] && other.corners[(j + 1) % 3] == corners[k] {
                    other.next[j] = t;
                }
            }
        }
    }

    fn set(&mut self, t: u32, corners: [u32; 3], next: [u32; 3], border: [Option<i32>; 3]) {
        self.triangles[t as usize] = Triangle { corners, next, border };
        for corner in corners {
            self.of[corner as usize] = t;
        }
    }

    /// Adds a point. False if another one lies exactly there.
    fn insert(&mut self, p: u32) -> bool {
        let mut t = self.last;
        let mut from = NONE;
        let zeros = loop {
            let now = *self.at(t);
            let mut zeros = [false; 3];
            let mut go = NONE;
            for (k, zero) in zeros.iter_mut().enumerate() {
                if now.next[k] == from && from != NONE {
                    continue;
                }
                match self.side(now.corners[k], now.corners[(k + 1) % 3], p) {
                    Less => {
                        go = now.next[k];
                        break;
                    }
                    Equal => *zero = true,
                    Greater => {}
                }
            }
            if go == NONE {
                break zeros;
            }
            from = t;
            t = go;
        };
        let Triangle { corners: [a, b, c], next, .. } = *self.at(t);
        let new = self.triangles.len() as u32;
        let mut waiting;
        match zeros.iter().filter(|&&zero| zero).count() {
            0 => {
                let fresh = Triangle { corners: [0; 3], next: [NONE; 3], border: [None; 3] };
                self.triangles.extend_from_slice(&[fresh; 2]);
                self.set(t, [a, b, p], [next[0], new, new + 1], [None; 3]);
                self.set(new, [b, c, p], [next[1], new + 1, t], [None; 3]);
                self.set(new + 1, [c, a, p], [next[2], t, new], [None; 3]);
                waiting = vec![t, new, new + 1];
            }
            1 => {
                let k = zeros.iter().position(|&zero| zero).unwrap_or(0);
                let u = next[k];
                let other = *self.at(u);
                let j = (0..3).find(|&j| other.next[j] == t).unwrap_or(0);
                let corners = [a, b, c];
                let (a, b, c) = (corners[k], corners[(k + 1) % 3], corners[(k + 2) % 3]);
                let d = other.corners[(j + 2) % 3];
                let fresh = Triangle { corners: [0; 3], next: [NONE; 3], border: [None; 3] };
                self.triangles.extend_from_slice(&[fresh; 2]);
                self.set(t, [b, c, p], [next[(k + 1) % 3], new, new + 1], [None; 3]);
                self.set(new, [c, a, p], [next[(k + 2) % 3], u, t], [None; 3]);
                self.set(u, [a, d, p], [other.next[(j + 1) % 3], new + 1, new], [None; 3]);
                self.set(new + 1, [d, b, p], [other.next[(j + 2) % 3], t, u], [None; 3]);
                waiting = vec![t, new, u, new + 1];
            }
            _ => return false,
        }
        for &t in &waiting {
            self.link(t, 0);
        }
        self.last = t;
        while let Some(t) = waiting.pop() {
            let u = self.at(t).next[0];
            if self.better(t, 0) {
                self.flip(t, 0);
                waiting.push(t);
                waiting.push(u);
            }
        }
        true
    }

    /// Does the point behind edge k lie in the circle through the triangle, and is there no border on the edge? Then the
    /// other diagonal is better, if both new triangles look up.
    fn better(&self, t: u32, k: usize) -> bool {
        let now = self.at(t);
        let u = now.next[k];
        if u == NONE || now.border[k].is_some() {
            return false;
        }
        let (a, b, c) = (now.corners[k], now.corners[(k + 1) % 3], now.corners[(k + 2) % 3]);
        let d = self.at(u).corners.iter().copied().find(|&d| d != a && d != b).unwrap_or(a);
        self.in_circle(now.corners, d) && self.side(d, c, a) == Greater && self.side(c, d, b) == Greater
    }

    /// Counts only a clear answer, so that nothing flips back and forth.
    fn in_circle(&self, corners: [u32; 3], d: u32) -> bool {
        let p = |i: u32| self.points[i as usize];
        let [a, b, c] = corners.map(|i| p(i) - p(d));
        let (aa, bb, cc) = (a.dot(a), b.dot(b), c.dot(c));
        let (bc, ca, ab) = (b.cross(c), c.cross(a), a.cross(b));
        let sum = aa * bc + bb * ca + cc * ab;
        let size = aa * (b.x * c.y).abs().max((b.y * c.x).abs())
            + bb * (c.x * a.y).abs().max((c.y * a.x).abs())
            + cc * (a.x * b.y).abs().max((a.y * b.x).abs());
        sum > 1e-14 * size
    }

    /// Replaces edge k of a triangle by the other diagonal of the two triangles beside it. Afterwards edge 0 of `t`
    /// and edge 0 of the other one are the two outer edges that came from the other one.
    fn flip(&mut self, t: u32, k: usize) {
        let now = *self.at(t);
        let u = now.next[k];
        let other = *self.at(u);
        let (a, b, c) = (now.corners[k], now.corners[(k + 1) % 3], now.corners[(k + 2) % 3]);
        let j = (0..3).find(|&j| other.corners[j] == b && other.corners[(j + 1) % 3] == a).unwrap_or(0);
        let d = other.corners[(j + 2) % 3];
        let (ca, bc) = ((k + 2) % 3, (k + 1) % 3);
        let (ad, db) = ((j + 1) % 3, (j + 2) % 3);
        self.set(t, [a, d, c], [other.next[ad], u, now.next[ca]], [other.border[ad], None, now.border[ca]]);
        self.set(u, [d, b, c], [other.next[db], now.next[bc], t], [other.border[db], now.border[bc], None]);
        self.link(t, 0);
        self.link(u, 1);
    }

    /// The triangle that has `from` as a corner and `to` as the next one, and the number of that corner.
    fn edge(&self, from: u32, to: u32) -> Option<(u32, usize)> {
        let start = self.of[from as usize];
        // The three points outside have no full ring of triangles, so there the search also goes the other way round.
        for way in [2, 0] {
            let mut t = start;
            loop {
                let now = self.at(t);
                let i = now.corners.iter().position(|&corner| corner == from)?;
                if now.corners[(i + 1) % 3] == to {
                    return Some((t, i));
                }
                t = now.next[(i + way) % 3];
                if t == start {
                    return None;
                }
                if t == NONE {
                    break;
                }
            }
        }
        None
    }

    /// Makes a border an edge of the triangles. False if it cannot be one, because it crosses another border or goes
    /// through a point.
    fn fix(&mut self, border: &Border) -> bool {
        let Border { from, to, count } = *border;
        if self.of[from as usize] == NONE || self.of[to as usize] == NONE {
            return false;
        }
        if self.edge(from, to).is_none() {
            let Some(mut crossed) = self.crossed(from, to) else {
                return false;
            };
            let mut tries = 20 + 4 * crossed.len() * crossed.len();
            while let Some((a, b)) = crossed.pop_front() {
                let Some((t, k)) = self.edge(a, b) else {
                    return false;
                };
                let u = self.at(t).next[k];
                let c = self.at(t).corners[(k + 2) % 3];
                let d = self.at(u).corners.iter().copied().find(|&d| d != a && d != b).unwrap_or(a);
                if tries == 0 {
                    return false;
                }
                tries -= 1;
                if self.side(c, d, a) == Greater && self.side(c, d, b) == Less
                    || self.side(c, d, a) == Less && self.side(c, d, b) == Greater
                {
                    self.flip(t, k);
                    let ends = [from, to];
                    if !ends.contains(&c) && !ends.contains(&d) && self.side(from, to, c) != self.side(from, to, d) {
                        crossed.push_back((c, d));
                    }
                } else {
                    crossed.push_back((a, b));
                }
            }
        }
        for (a, b, count) in [(from, to, count), (to, from, -count)] {
            let Some((t, k)) = self.edge(a, b) else {
                return false;
            };
            let own = &mut self.triangles[t as usize].border[k];
            *own = Some(own.unwrap_or(0) + count);
        }
        true
    }

    /// Gives what borders count that cannot be edges to the edges beside them, from one end to the other. A gap in the
    /// borders would turn over everything around it; so only the strip between a border and its way is left for `close`.
    fn go_around(&mut self, borders: &[Border]) {
        if borders.iter().all(|border| border.count == 0) {
            return;
        }
        let outside = self.points.len() - 3;
        let mut beside: Vec<Vec<u32>> = vec![Vec::new(); outside];
        for t in &self.triangles {
            for k in 0..3 {
                let (from, to) = (t.corners[k] as usize, t.corners[(k + 1) % 3]);
                if from < outside && (to as usize) < outside {
                    beside[from].push(to);
                }
            }
        }
        for border in borders.iter().filter(|border| border.count != 0) {
            for (from, to) in self.way(&beside, border.from, border.to) {
                for (a, b, count) in [(from, to, border.count), (to, from, -border.count)] {
                    if let Some((t, k)) = self.edge(a, b) {
                        let own = &mut self.triangles[t as usize].border[k];
                        *own = Some(own.unwrap_or(0) + count);
                    }
                }
            }
        }
    }

    /// The edges from one point to another between which and the straight line there is the least room. Empty when there is
    /// no way.
    fn way(&self, beside: &[Vec<u32>], from: u32, to: u32) -> Vec<(u32, u32)> {
        let place = |i: u32| self.points[i as usize];
        let (start, along) = (place(from), place(to) - place(from));
        let square = along.dot(along);
        // From the straight line, and beyond its ends from them
        let off = |i: u32| {
            let own = place(i) - start;
            let part = if square > 0.0 { (own.dot(along) / square).clamp(0.0, 1.0) } else { 0.0 };
            let across = own - along * part;
            across.dot(across).sqrt()
        };
        let mut least = vec![f64::INFINITY; beside.len()];
        let mut back = vec![NONE; beside.len()];
        let mut waiting = BinaryHeap::from([Reverse((0, from))]);
        least[from as usize] = 0.0;
        while let Some(Reverse((bits, i))) = waiting.pop() {
            if i == to {
                break;
            }
            // Bits of numbers from 0 upwards have the order of the numbers.
            let so_far = f64::from_bits(bits);
            if so_far > least[i as usize] {
                continue;
            }
            for &next in &beside[i as usize] {
                let step = place(next) - place(i);
                // Of ways without any room between, the shortest
                let room = step.dot(step).sqrt() * (off(i) + off(next) + 1e-9 * square.sqrt());
                if so_far + room < least[next as usize] {
                    least[next as usize] = so_far + room;
                    back[next as usize] = i;
                    waiting.push(Reverse(((so_far + room).to_bits(), next)));
                }
            }
        }
        let mut found = Vec::new();
        let mut now = to;
        while now != from {
            let before = back[now as usize];
            if before == NONE {
                return Vec::new();
            }
            found.push((before, now));
            now = before;
        }
        found
    }

    /// The edges between two points, in their order. `None` if a border or a point is in the way.
    fn crossed(&self, from: u32, to: u32) -> Option<VecDeque<(u32, u32)>> {
        let start = self.of[from as usize];
        let mut t = start;
        let mut k = loop {
            let now = self.at(t);
            let i = now.corners.iter().position(|&corner| corner == from)?;
            let (a, b) = (now.corners[(i + 1) % 3], now.corners[(i + 2) % 3]);
            if self.side(from, a, to) == Greater && self.side(from, b, to) == Less {
                break (i + 1) % 3;
            }
            t = now.next[(i + 2) % 3];
            if t == start || t == NONE {
                return None;
            }
        };
        let mut found = VecDeque::new();
        loop {
            let now = self.at(t);
            let (a, b) = (now.corners[k], now.corners[(k + 1) % 3]);
            if now.border[k].is_some() {
                return None;
            }
            found.push_back((a, b));
            t = now.next[k];
            let other = self.at(t);
            let j = (0..3).find(|&j| other.corners[j] == b && other.corners[(j + 1) % 3] == a)?;
            let c = other.corners[(j + 2) % 3];
            if c == to {
                return Some(found);
            }
            k = match self.side(from, to, c) {
                Greater => (j + 1) % 3,
                Less => (j + 2) % 3,
                Equal => return None,
            };
        }
    }

    /// Better triangles wherever no border is in the way.
    fn improve(&mut self) {
        let mut waiting: Vec<u32> = (0..self.triangles.len() as u32).collect();
        let mut tries = 60 * waiting.len();
        while let Some(t) = waiting.pop() {
            for k in 0..3 {
                if tries > 0 && self.better(t, k) {
                    let u = self.at(t).next[k];
                    tries -= 1;
                    self.flip(t, k);
                    waiting.push(u);
                    waiting.push(t);
                    break;
                }
            }
        }
    }

    /// The triangles that the borders enclose. False if the borders contradict each other.
    fn covered(&self) -> (Vec<([u32; 3], i32)>, bool) {
        let outside = self.points.len() as u32 - 3;
        let mut depth: Vec<Option<i32>> = vec![None; self.triangles.len()];
        let start = self.of[outside as usize];
        depth[start as usize] = Some(0);
        let mut waiting = vec![(start, 0)];
        let mut fits = true;
        while let Some((t, own)) = waiting.pop() {
            let now = self.at(t);
            for k in 0..3 {
                if now.next[k] == NONE {
                    continue;
                }
                let there = own - now.border[k].unwrap_or(0);
                match depth[now.next[k] as usize] {
                    None => {
                        depth[now.next[k] as usize] = Some(there);
                        waiting.push((now.next[k], there));
                    }
                    Some(known) => fits &= known == there,
                }
            }
        }
        let mut triangles = Vec::new();
        for (t, depth) in self.triangles.iter().zip(&depth) {
            let count = depth.unwrap_or(0);
            if count != 0 {
                if t.corners.iter().any(|&corner| corner >= outside) {
                    fits = false;
                } else {
                    triangles.push((t.corners, count));
                }
            }
        }
        (triangles, fits)
    }
}

/// Adds triangles until the borders of all of them together are the wanted ones. For borders that cross.
fn close(triangles: &mut Vec<([u32; 3], i32)>, borders: &[Border]) {
    let mut missing: Vec<(u32, u32, i32)> = Vec::new();
    let mut add = |from: u32, to: u32, count: i32| {
        missing.push(if from < to { (from, to, count) } else { (to, from, -count) });
    };
    for border in borders {
        add(border.from, border.to, border.count);
    }
    for (corners, count) in triangles.iter() {
        for k in 0..3 {
            add(corners[k], corners[(k + 1) % 3], -count);
        }
    }
    missing.sort_unstable();
    missing.dedup_by(|next, kept| {
        let same = (next.0, next.1) == (kept.0, kept.1);
        if same {
            kept.2 += next.2;
        }
        same
    });
    missing.retain(|step| step.2 != 0);
    // Each step from a to b of what is missing becomes the triangle (first, a, b). The other two edges of all these
    // triangles cancel, because as many steps arrive at every point as leave it. Steps that hang together have a first
    // point of their own, so that borders that cross in two places get no triangles from one place to the other.
    let mut place: Vec<u32> = missing.iter().flat_map(|step| [step.0, step.1]).collect();
    place.sort_unstable();
    place.dedup();
    let mut group = Groups::new(place.len());
    let at = |point: u32| place.partition_point(|&other| other < point) as u32;
    for &(from, to, _) in &missing {
        group.join(at(from), at(to));
    }
    let mut first = vec![NONE; place.len()];
    for (from, to, count) in missing {
        let first = &mut first[group.of(at(from)) as usize];
        if *first == NONE {
            *first = from;
        }
        if from != *first && to != *first {
            triangles.push(([*first, from, to], count));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loops(sizes: &[u32]) -> Vec<Border> {
        let mut borders = Vec::new();
        let mut first = 0;
        for &size in sizes {
            for i in 0..size {
                borders.push(Border { from: first + i, to: first + (i + 1) % size, count: 1 });
            }
            first += size;
        }
        borders
    }

    fn area(points: &[Vec2], filled: &Triangles) -> f64 {
        let p = |i: u32| points[i as usize];
        filled.iter().map(|([a, b, c], n)| *n as f64 * (p(*b) - p(*a)).cross(p(*c) - p(*a)) / 2.0).sum()
    }

    /// The borders of the triangles are the given ones.
    fn exact(filled: &Triangles, borders: &[Border]) -> bool {
        let mut copy = filled.clone();
        close(&mut copy, borders);
        copy.len() == filled.len()
    }

    fn circle(x: f64, y: f64, radius: f64, count: u32, way: f64) -> Vec<Vec2> {
        let point = |i: u32| {
            let angle = way * std::f64::consts::TAU * i as f64 / count as f64;
            Vec2::new(x + radius * angle.cos(), y + radius * angle.sin())
        };
        (0..count).map(point).collect()
    }

    #[test]
    fn a_plate_with_holes() {
        let mut points = vec![(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)]
            .into_iter()
            .map(|(x, y)| Vec2::new(x, y))
            .collect::<Vec<_>>();
        let mut sizes = vec![4];
        for i in 0..20 {
            for j in 0..10 {
                points.extend(circle(1.0 + 1.4 * i as f64, 1.0 + 1.9 * j as f64, 0.6, 24, -1.0));
                sizes.push(24);
            }
        }
        let borders = loops(&sizes);
        let (filled, clean) = fill_or_overlap(&points, &borders);
        assert!(clean && exact(&filled, &borders));
        assert_eq!(filled.len(), points.len() + 2 * 200 - 2);
        let hole = 12.0 * 0.36 * (std::f64::consts::TAU / 24.0).sin();
        assert!((area(&points, &filled) - (600.0 - 200.0 * hole)).abs() < 1e-9);
    }

    #[test]
    fn a_hole_that_touches_the_rim_in_a_corner() {
        let points =
            [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (1.0, 2.0), (2.0, 1.0)].map(|(x, y)| Vec2::new(x, y));
        let mut borders = loops(&[4]);
        borders.extend([(0, 4), (4, 5), (5, 0)].map(|(from, to)| Border { from, to, count: 1 }));
        let (filled, clean) = fill_or_overlap(&points, &borders);
        assert!(clean && exact(&filled, &borders));
        assert_eq!(area(&points, &filled), 16.0 - 1.5);
    }

    #[test]
    fn a_long_border_beside_two_circles() {
        // The first triangles beside the long border reach to the points far outside, which have no full ring of
        // triangles around them.
        let mut points =
            [(-90.0, 50.0), (-70.0, 20.0), (70.0, 20.0), (90.0, 50.0)].map(|(x, y)| Vec2::new(x, y)).to_vec();
        points.extend(circle(60.0, 26.0, 6.0, 150, -1.0));
        points.extend(circle(-60.0, 26.0, 6.0, 150, -1.0));
        let borders = loops(&[4, 150, 150]);
        let (filled, clean) = fill_or_overlap(&points, &borders);
        assert!(clean && exact(&filled, &borders));
        let circles = 150.0 * 36.0 * (std::f64::consts::TAU / 150.0).sin();
        assert!((area(&points, &filled) - (160.0 * 30.0 - circles)).abs() < 1e-9);
    }

    #[test]
    fn crossing_borders_are_all_used() {
        let points = [(0.0, 0.0), (4.0, 0.0), (0.0, 4.0), (4.0, 4.0)].map(|(x, y)| Vec2::new(x, y));
        let borders = loops(&[4]);
        let (filled, clean) = fill_or_overlap(&points, &borders);
        assert!(!clean && exact(&filled, &borders));
    }

    #[test]
    fn borders_that_cross_in_two_places_get_triangles_in_both() {
        let points = [0.0, 1000.0].map(|x| [(x, 0.0), (x + 4.0, 0.0), (x, 4.0), (x + 4.0, 4.0)]);
        let points = points.concat().into_iter().map(|(x, y)| Vec2::new(x, y)).collect::<Vec<_>>();
        let borders = loops(&[4, 4]);
        let (filled, clean) = fill_or_overlap(&points, &borders);
        assert!(!clean && exact(&filled, &borders));
        // No triangle reaches from one place to the other.
        assert!(filled.iter().all(|(t, _)| t.iter().all(|corner| corner / 4 == t[0] / 4)), "{filled:?}");
    }

    /// What the triangles cover that look the wrong way.
    fn turned(points: &[Vec2], filled: &Triangles) -> f64 {
        filled.iter().map(|triangle| (-area(points, &vec![*triangle])).max(0.0)).sum()
    }

    #[test]
    fn a_small_crossing_turns_over_only_what_lies_beside_it() {
        // A plate of 100 x 100 with 81 square holes. A corner of the first and of the second hole go through each other by
        // 0.01: together they are the area of two triangles, 0.01 wide and 0.02 high.
        let mut points =
            [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)].map(|(x, y)| Vec2::new(x, y)).to_vec();
        let mut sizes = vec![4];
        for i in 0..81 {
            let middle = Vec2::new(10.0 + 10.0 * f64::from(i % 9), 10.0 + 10.0 * f64::from(i / 9));
            let long = if i < 2 { 5.005 } else { 3.0 };
            points.extend([(0.0, -3.0), (-long, 0.0), (0.0, 3.0), (long, 0.0)].map(|(x, y)| middle + Vec2::new(x, y)));
            sizes.push(4);
        }
        let borders = loops(&sizes);
        let (filled, clean) = fill_or_overlap(&points, &borders);
        assert!(!clean && exact(&filled, &borders));
        let holes = 79.0 * 18.0 + 2.0 * 2.0 * 5.005 * 3.0;
        assert!((area(&points, &filled) - (10_000.0 - holes)).abs() < 1e-9);
        // Triangles between a border and its way go from corner to corner, so they are as long as a side of a hole.
        let over = turned(&points, &filled);
        assert!(over < 0.01 * 5.9, "{over}");
    }

    #[test]
    fn a_wall_is_an_edge_of_the_triangles() {
        let points =
            [(0.0, 0.0), (9.0, 0.0), (9.0, 1.0), (5.0, 1.0), (0.0, 1.0), (4.0, 0.0)].map(|(x, y)| Vec2::new(x, y));
        let mut borders: Vec<Border> =
            [(0, 5), (5, 1), (1, 2), (2, 3), (3, 4), (4, 0)].map(|(from, to)| Border { from, to, count: 1 }).to_vec();
        borders.push(Border { from: 1, to: 4, count: 0 });
        let (filled, clean) = fill_or_overlap(&points, &borders);
        assert!(clean);
        let with = |a: u32, b: u32| filled.iter().filter(|(t, _)| t.contains(&a) && t.contains(&b)).count();
        assert_eq!((with(1, 4), filled.len()), (2, 4));
    }
}
