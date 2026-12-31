// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fills a flat region with triangles between given points and lines, with exact answers about every side.
//!
//! The points are put in one after the other, then every line is brought in by turning the sides that cross it (Sloan,
//! "A fast algorithm for generating constrained Delaunay triangulations", 1993). Where it does not matter, the triangles
//! are turned so that they get as even as rounded numbers can tell.

use super::place::{Flat, Places};
use std::cmp::Ordering::{Equal, Greater};
use std::collections::{HashMap, HashSet, VecDeque};

const NONE: u32 = u32::MAX;

struct Net<'a> {
    places: &'a Places,
    flat: Flat,
    /// Counter-clockwise.
    corners: Vec<[u32; 3]>,
    /// The triangle beyond the side from corner k to the next one.
    beside: Vec<[u32; 3]>,
    /// A triangle at each point.
    at: HashMap<u32, u32>,
    last: u32,
}

/// Triangles between all of the points, counter-clockwise as `flat` looks. Every line is a side of some of them. The
/// `frame` is a triangle that holds all points inside; what lies between it and the points comes back, too.
///
/// No point may lie on a line but its two ends, and no two lines may cross.
pub fn filled(
    places: &Places,
    flat: Flat,
    frame: [u32; 3],
    points: &[u32],
    lines: &[[u32; 2]],
) -> Result<Vec<[u32; 3]>, String> {
    let mut net = Net {
        places,
        flat,
        corners: vec![frame],
        beside: vec![[NONE; 3]],
        at: frame.iter().map(|&corner| (corner, 0)).collect(),
        last: 0,
    };
    for &p in points {
        net.insert(p)?;
    }
    for &line in lines {
        net.draw(line)?;
    }
    let fixed: HashSet<[u32; 2]> = lines.iter().map(|&[a, b]| [a.min(b), a.max(b)]).collect();
    net.even_out(&fixed);
    Ok(net.corners)
}

impl Net<'_> {
    fn turn(&self, a: u32, b: u32, c: u32) -> std::cmp::Ordering {
        self.places.turn(self.flat, [a, b, c])
    }

    fn insert(&mut self, p: u32) -> Result<(), String> {
        let (t, on) = self.find(p)?;
        let mut waiting = Vec::new();
        match on {
            None => self.divide(t, p, &mut waiting),
            Some(k) => self.divide_side(t, k, p, &mut waiting),
        }
        // Turn sides around the new point while the point beyond lies in the circle; this can only end
        let mut steps = 0;
        while let Some((t, k)) = waiting.pop() {
            steps += 1;
            if steps > 10_000 {
                break;
            }
            let other = self.beside[t as usize][k];
            if self.corners[t as usize][(k + 2) % 3] == p && other != NONE && self.better(t, k) {
                self.flip(t, k);
                for t in [t, other] {
                    let k = self.side_before(t, p);
                    waiting.push((t, k));
                }
            }
        }
        Ok(())
    }

    /// The side of a triangle that lies across from a corner.
    fn side_before(&self, t: u32, p: u32) -> usize {
        let k = self.corners[t as usize].iter().position(|&corner| corner == p).unwrap_or(0);
        (k + 1) % 3
    }

    /// The triangle in which a new point lies, and the side on which it lies when it does.
    fn find(&self, p: u32) -> Result<(u32, Option<usize>), String> {
        let look = |t: u32| -> Result<(u32, Option<usize>), usize> {
            let corners = self.corners[t as usize];
            let mut on = None;
            for k in 0..3 {
                match self.turn(corners[k], corners[(k + 1) % 3], p) {
                    Greater => {}
                    Equal => on = Some(k),
                    _ => return Err(k),
                }
            }
            Ok((t, on))
        };
        let mut t = self.last;
        // Walk towards the point. In a net that is not quite even the walk could go round in a circle
        for step in 0..self.corners.len() {
            match look(t) {
                Ok(found) => return Ok(found),
                Err(k) => {
                    let mut next = self.beside[t as usize][k];
                    if step % 7 == 6 {
                        // Another way out now and then
                        let corners = self.corners[t as usize];
                        let out = |k: usize| self.turn(corners[k], corners[(k + 1) % 3], p).is_lt();
                        if let Some(k) = (0..3).rev().find(|&k| out(k)) {
                            next = self.beside[t as usize][k];
                        }
                    }
                    if next == NONE {
                        break;
                    }
                    t = next;
                }
            }
        }
        (0..self.corners.len() as u32)
            .find_map(|t| look(t).ok())
            .ok_or_else(|| "a point lies in no triangle".to_string())
    }

    /// Tells the triangle beyond a side of `t` that `t` is there.
    fn tell(&mut self, t: u32, k: usize) {
        let (from, to) = (self.corners[t as usize][k], self.corners[t as usize][(k + 1) % 3]);
        let other = self.beside[t as usize][k];
        if other != NONE {
            let theirs = self.corners[other as usize];
            if let Some(j) = (0..3).find(|&j| theirs[j] == to && theirs[(j + 1) % 3] == from) {
                self.beside[other as usize][j] = t;
            }
        }
    }

    fn put(&mut self, t: u32, corners: [u32; 3], beside: [u32; 3]) {
        if t as usize == self.corners.len() {
            self.corners.push(corners);
            self.beside.push(beside);
        } else {
            self.corners[t as usize] = corners;
            self.beside[t as usize] = beside;
        }
        for corner in corners {
            self.at.insert(corner, t);
        }
        self.last = t;
    }

    /// One triangle becomes three around a point in it.
    fn divide(&mut self, t: u32, p: u32, waiting: &mut Vec<(u32, usize)>) {
        let ([a, b, c], [ab, bc, ca]) = (self.corners[t as usize], self.beside[t as usize]);
        let new = self.corners.len() as u32;
        self.put(t, [a, b, p], [ab, new, new + 1]);
        self.put(new, [b, c, p], [bc, new + 1, t]);
        self.put(new + 1, [c, a, p], [ca, t, new]);
        for t in [t, new, new + 1] {
            self.tell(t, 0);
            waiting.push((t, 0));
        }
    }

    /// The two triangles at a side become four around a point on it.
    fn divide_side(&mut self, t: u32, k: usize, p: u32, waiting: &mut Vec<(u32, usize)>) {
        let turned = |list: [u32; 3], k: usize| [list[k], list[(k + 1) % 3], list[(k + 2) % 3]];
        let ([a, b, c], [other, bc, ca]) = (turned(self.corners[t as usize], k), turned(self.beside[t as usize], k));
        let new = self.corners.len() as u32;
        if other == NONE {
            self.put(t, [a, p, c], [NONE, new, ca]);
            self.put(new, [p, b, c], [NONE, bc, t]);
            for (t, k) in [(t, 2), (new, 1)] {
                self.tell(t, k);
                waiting.push((t, k));
            }
            return;
        }
        let theirs = self.corners[other as usize];
        let j = (0..3).find(|&j| theirs[j] == b).unwrap_or(0);
        let ([_, _, d], [_, ad, db]) = (turned(theirs, j), turned(self.beside[other as usize], j));
        self.put(t, [a, p, c], [new + 1, new, ca]);
        self.put(new, [p, b, c], [other, bc, t]);
        self.put(other, [b, p, d], [new, new + 1, db]);
        self.put(new + 1, [p, a, d], [t, ad, other]);
        for (t, k) in [(t, 2), (new, 1), (other, 2), (new + 1, 1)] {
            self.tell(t, k);
            waiting.push((t, k));
        }
    }

    /// The four corners around a side: its two ends with the corner of `t` and the one beyond between them.
    fn around(&self, t: u32, k: usize) -> Option<[u32; 4]> {
        let own = self.corners[t as usize];
        let other = self.beside[t as usize][k];
        if other == NONE {
            return None;
        }
        let (a, b, c) = (own[k], own[(k + 1) % 3], own[(k + 2) % 3]);
        let d = *self.corners[other as usize].iter().find(|&&corner| corner != a && corner != b)?;
        Some([a, d, b, c])
    }

    /// Whether the side can be turned at all: the four corners make a figure that bulges at each of them.
    fn can_flip(&self, t: u32, k: usize) -> bool {
        self.around(t, k).is_some_and(|[a, d, b, c]| self.turn(c, d, b).is_gt() && self.turn(d, c, a).is_gt())
    }

    /// Whether the two triangles at a side get more even when it is turned: by the circle, in rounded numbers.
    fn better(&self, t: u32, k: usize) -> bool {
        let Some([a, d, b, c]) = self.around(t, k) else { return false };
        let from = self.places.near[d as usize];
        let at = |i: u32| {
            let p = self.places.near[i as usize];
            let (x, y) = (p[self.flat.u] - from[self.flat.u], p[self.flat.v] - from[self.flat.v]);
            (x, y, x * x + y * y)
        };
        let (p, q, r) = (at(a), at(b), at(c));
        let parts = [p.2 * (q.0 * r.1 - r.0 * q.1), q.2 * (r.0 * p.1 - p.0 * r.1), r.2 * (p.0 * q.1 - q.0 * p.1)];
        let sum = parts[0] + parts[1] + parts[2];
        // Clearly inside, so that two ways that are equally good do not take turns for ever
        sum > 1e-9 * (parts[0].abs() + parts[1].abs() + parts[2].abs()) && self.can_flip(t, k)
    }

    /// Turns the side: the triangles then meet in the line between the two other corners.
    fn flip(&mut self, t: u32, k: usize) {
        let Some([a, d, b, c]) = self.around(t, k) else { return };
        let other = self.beside[t as usize][k];
        let theirs = self.corners[other as usize];
        let j = (0..3).find(|&j| theirs[j] == b).unwrap_or(0);
        let [bc, ca] = [1, 2].map(|i| self.beside[t as usize][(k + i) % 3]);
        let [ad, db] = [1, 2].map(|i| self.beside[other as usize][(j + i) % 3]);
        self.put(t, [a, d, c], [ad, other, ca]);
        self.put(other, [d, b, c], [db, bc, t]);
        for (t, k) in [(t, 0), (t, 2), (other, 0), (other, 1)] {
            self.tell(t, k);
        }
    }

    /// Brings a line in as a side.
    fn draw(&mut self, [a, b]: [u32; 2]) -> Result<(), String> {
        let mut crossing: VecDeque<[u32; 2]> = self.crossed(a, b)?.into();
        let most = 1000 + 100 * crossing.len() * (crossing.len() + 1);
        for _ in 0..most {
            let Some([p, q]) = crossing.pop_front() else { return Ok(()) };
            let Some((t, k)) = self.side(p, q) else { return Err("a side was lost".to_string()) };
            if !self.can_flip(t, k) {
                crossing.push_back([p, q]);
                continue;
            }
            let Some([_, d, _, c]) = self.around(t, k) else { return Err("a side has nothing beyond it".to_string()) };
            self.flip(t, k);
            if d != a && d != b && c != a && c != b && self.turn(a, b, d) != self.turn(a, b, c) {
                crossing.push_back([d, c]);
            }
        }
        if crossing.is_empty() { Ok(()) } else { Err("a line could not be drawn".to_string()) }
    }

    /// The triangle that has a side in this direction, or in the other one.
    fn side(&self, a: u32, b: u32) -> Option<(u32, usize)> {
        self.fan(a).into_iter().find_map(|(t, k)| {
            let corners = self.corners[t as usize];
            if corners[(k + 1) % 3] == b {
                Some((t, k))
            } else {
                (corners[(k + 2) % 3] == b).then_some((t, (k + 2) % 3))
            }
        })
    }

    /// The triangles around a point, each with the place of the point in it.
    fn fan(&self, p: u32) -> Vec<(u32, usize)> {
        let Some(&first) = self.at.get(&p) else { return Vec::new() };
        let place = |t: u32| self.corners[t as usize].iter().position(|&corner| corner == p);
        let mut fan = Vec::new();
        let mut t = first;
        while let Some(k) = place(t) {
            fan.push((t, k));
            t = self.beside[t as usize][(k + 2) % 3];
            if t == first || t == NONE {
                break;
            }
        }
        if t == NONE {
            // A corner of the frame: also the other way round
            t = first;
            while let Some(k) = place(t) {
                t = self.beside[t as usize][k];
                if t == NONE {
                    break;
                }
                if let Some(k) = place(t) {
                    fan.push((t, k));
                }
            }
        }
        fan
    }

    /// The sides that a line crosses, from its start to its end.
    fn crossed(&self, a: u32, b: u32) -> Result<Vec<[u32; 2]>, String> {
        let mut found = Vec::new();
        let mut now = None;
        for (t, k) in self.fan(a) {
            let corners = self.corners[t as usize];
            let (p, q) = (corners[(k + 1) % 3], corners[(k + 2) % 3]);
            if p == b || q == b {
                return Ok(found);
            }
            // p to the right of the line and q to the left of it; the line leaves between them
            if self.turn(a, b, p).is_lt() && self.turn(a, b, q).is_gt() {
                now = Some((t, (k + 1) % 3));
                break;
            }
        }
        let Some((mut t, mut k)) = now else { return Err("a line begins on another point".to_string()) };
        for _ in 0..self.corners.len() {
            let corners = self.corners[t as usize];
            let (p, q) = (corners[k], corners[(k + 1) % 3]);
            found.push([p, q]);
            let next = self.beside[t as usize][k];
            if next == NONE {
                return Err("a line leaves the frame".to_string());
            }
            let theirs = self.corners[next as usize];
            let j = (0..3).find(|&j| theirs[j] == q).unwrap_or(0);
            let tip = theirs[(j + 2) % 3];
            if tip == b {
                return Ok(found);
            }
            t = next;
            // The side from q to p is number j; then come p to the tip and the tip to q
            k = match self.turn(a, b, tip) {
                Greater => (j + 1) % 3,
                Equal => return Err("a line goes through another point".to_string()),
                _ => (j + 2) % 3,
            };
        }
        Err("a line does not end".to_string())
    }

    /// Turns sides that are no lines while that makes the triangles more even.
    fn even_out(&mut self, fixed: &HashSet<[u32; 2]>) {
        for _ in 0..10 {
            let mut changed = false;
            for t in 0..self.corners.len() as u32 {
                for k in 0..3 {
                    let [a, b] = [self.corners[t as usize][k], self.corners[t as usize][(k + 1) % 3]];
                    if !fixed.contains(&[a.min(b), a.max(b)]) && self.better(t, k) {
                        self.flip(t, k);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }
}
