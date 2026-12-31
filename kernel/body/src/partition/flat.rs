// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles inside a flat border that contain given points and given lines.
//!
//! Two faces that lie on each other have to get the same triangles where they do, although each is divided on its own.
//! So the triangles depend on nothing but the points and lines there: they are those of the lower hull of the points
//! lifted by the square of their distance from one place (Delaunay's triangles), computed with exact signs, and where
//! four points lie on a circle, the one with the lowest number gets the diagonal.

use super::pool::{Pool, to_segment};
use area2d::triangulate;
use num::{Vec2, Vec3, side_of_line, side_of_plane};
use std::cmp::Ordering;
use std::collections::BTreeMap;

const NONE: u32 = u32::MAX;

/// Flips come to an end by themselves; this only stops a net that is folded by rounding.
const FLIPS: usize = 200;

pub struct Flat {
    /// The points as seen along an axis, and lifted.
    at: Vec<Vec3>,
    /// Their numbers in the pool.
    name: Vec<u32>,
    local: BTreeMap<u32, u32>,
    axis: usize,
    corners: Vec<u32>,
    /// For each side the same side in the triangle beyond it.
    across: Vec<u32>,
    fixed: Vec<bool>,
    /// A side that starts at each point.
    from: Vec<u32>,
    mirrored: bool,
}

/// The next side of the same triangle.
fn after(side: u32) -> u32 {
    if side % 3 == 2 { side - 2 } else { side + 1 }
}

fn before(side: u32) -> u32 {
    after(after(side))
}

/// The axis along which a plane is looked at. The same for all triangles of one plane, also where rounding turns them a
/// little: it changes at slopes that hardly anybody draws, and not at 45 degrees.
fn axis_of(normal: Vec3) -> usize {
    let size = normal.length();
    if normal.z.abs() >= 0.561 * size {
        2
    } else if normal.x.abs() >= 0.561 * size {
        0
    } else {
        1
    }
}

/// So many times the reach a point can lie beside a side that it divides: where two sides cross, half of the reach to the
/// middle between them, and from there the whole reach to a point that is there already.
const BESIDE: f64 = 1.6;

/// Fills a border with triangles. Each side of the border runs from its first to its second point, and the area lies to
/// the left of it, seen against the normal. `inner` are points in the area, `ties` lines between any two points that
/// have to become sides. Where two ties cross, the pool gets a point.
///
/// The triangles have the numbers of the pool and look along the normal. With them comes why a tie did not become a side
/// as a whole: where a face is hardly wider than the reach, points on its borders lie beyond each other, and a line
/// between two of them leaves it. The other ties are sides all the same.
pub fn fill(
    pool: &mut Pool,
    normal: Vec3,
    border: &[(u32, u32)],
    inner: &[u32],
    ties: &[(u32, u32)],
) -> Result<(Vec<[u32; 3]>, Option<String>), String> {
    let loops = loops(border);
    if loops.is_empty() {
        return Ok((Vec::new(), None));
    }
    let axis = axis_of(normal);
    let mirrored = [normal.x, normal.y, normal.z][axis] < 0.0;
    let mut flat = Flat {
        at: Vec::new(),
        name: Vec::new(),
        local: BTreeMap::new(),
        axis,
        corners: Vec::new(),
        across: Vec::new(),
        fixed: Vec::new(),
        from: Vec::new(),
        mirrored,
    };
    flat.start(pool, loops)?;
    let mut left = None;
    for &point in inner {
        // Points along the border can bend it over a point that is hardly farther away. Then that is beside the face, and
        // in the next round it is within the reach of the new border or in the triangles there
        if let Err(why) = flat.insert(pool, point) {
            flat.local.remove(&point);
            left = left.or(Some(why));
        }
    }
    for &(a, b) in ties {
        if let Err(why) = flat.tie(pool, a, b) {
            left = left.or(Some(why));
        }
    }
    flat.improve(pool);
    Ok((flat.triangles(), left))
}

/// The closed ways along the sides of a border. Sides that run back and forth cancel out, and a way that comes to a
/// point again ends there.
fn loops(border: &[(u32, u32)]) -> Vec<Vec<u32>> {
    let mut count: BTreeMap<(u32, u32), i32> = BTreeMap::new();
    for &(a, b) in border {
        if a != b {
            *count.entry((a.min(b), a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
        }
    }
    let mut next: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (&(a, b), &count) in count.iter().filter(|(_, count)| **count != 0) {
        let (from, to) = if count > 0 { (a, b) } else { (b, a) };
        for _ in 0..count.abs() {
            next.entry(from).or_default().push(to);
        }
    }
    let mut loops = Vec::new();
    let starts: Vec<u32> = next.keys().copied().collect();
    for start in starts {
        while next.get(&start).is_some_and(|ways| !ways.is_empty()) {
            let mut way = vec![start];
            while let Some(to) = way.last().and_then(|last| next.get_mut(last)).and_then(|ways| ways.pop()) {
                match way.iter().position(|&point| point == to) {
                    Some(first) => {
                        loops.push(way.split_off(first));
                        if first > 0 {
                            way.push(to);
                        } else {
                            break;
                        }
                    }
                    None => way.push(to),
                }
            }
        }
    }
    loops
}

impl Flat {
    fn seen(&self, pool: &Pool, point: u32) -> Vec3 {
        let p = pool.at(point) - pool.middle;
        let [x, y] = match self.axis {
            0 => [p.y, p.z],
            1 => [p.z, p.x],
            _ => [p.x, p.y],
        };
        Vec3::new(x, y, x * x + y * y)
    }

    fn add(&mut self, pool: &Pool, point: u32) -> u32 {
        if let Some(&known) = self.local.get(&point) {
            return known;
        }
        let number = self.at.len() as u32;
        self.at.push(self.seen(pool, point));
        self.name.push(point);
        self.from.push(NONE);
        self.local.insert(point, number);
        number
    }

    fn start(&mut self, pool: &Pool, loops: Vec<Vec<u32>>) -> Result<(), String> {
        let mut ways: Vec<Vec<u32>> = Vec::new();
        for ring in loops {
            let mut way: Vec<u32> = ring.into_iter().map(|point| self.add(pool, point)).collect();
            if self.mirrored {
                way.reverse();
            }
            ways.push(way);
        }
        let points: Vec<Vec2> = self.at.iter().map(|p| Vec2::new(p.x, p.y)).collect();
        let found = triangulate(&points, &ways).map_err(|error| error.text)?;
        self.corners = found.triangles.concat();
        self.across = vec![NONE; self.corners.len()];
        self.fixed = vec![false; self.corners.len()];
        let mut open: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
        for side in 0..self.corners.len() as u32 {
            let (a, b) = self.ends(side);
            self.from[a as usize] = side;
            match open.get_mut(&(b, a)).and_then(|sides| sides.pop()) {
                Some(other) => self.join(side, other),
                None => open.entry((a, b)).or_default().push(side),
            }
        }
        Ok(())
    }

    fn ends(&self, side: u32) -> (u32, u32) {
        (self.corners[side as usize], self.corners[after(side) as usize])
    }

    fn join(&mut self, side: u32, other: u32) {
        self.across[side as usize] = other;
        if other != NONE {
            self.across[other as usize] = side;
        }
    }

    fn turn(&self, a: u32, b: u32, c: u32) -> Ordering {
        let at = |i: u32| Vec2::new(self.at[i as usize].x, self.at[i as usize].y);
        side_of_line(at(a), at(b), at(c))
    }

    /// Puts a point into the triangle that it lies in.
    fn insert(&mut self, pool: &Pool, point: u32) -> Result<u32, String> {
        if let Some(&known) = self.local.get(&point) {
            return Ok(known);
        }
        let p = self.add(pool, point);
        // The walk can end at a hole or go in circles
        if self.walk(p) || (0..self.corners.len() as u32 / 3).any(|t| self.put(t, p).is_none()) {
            return Ok(p);
        }
        let place = pool.at(point);
        Err(format!("the point {} {} {} is not in its face", place.x, place.y, place.z))
    }

    /// Goes from the newest triangle towards a point, across one side after the other, and puts it in there.
    fn walk(&mut self, p: u32) -> bool {
        let mut t = (self.corners.len() as u32 / 3).saturating_sub(1);
        for _ in 0..self.corners.len() / 3 {
            match self.put(t, p) {
                None => return true,
                Some(NONE) => return false,
                Some(side) => t = side / 3,
            }
        }
        false
    }

    /// Puts a point into a triangle. If it is not in there, the answer is the side beyond the one that it lies behind,
    /// or `NONE`.
    fn put(&mut self, t: u32, p: u32) -> Option<u32> {
        let sides = [3 * t, 3 * t + 1, 3 * t + 2];
        let turns = sides.map(|side| {
            let (a, b) = self.ends(side);
            self.turn(a, b, p)
        });
        if let Some(behind) = turns.iter().position(|turn| *turn == Ordering::Less) {
            return Some(self.across[sides[behind] as usize]);
        }
        match turns.iter().filter(|turn| **turn == Ordering::Equal).count() {
            0 => self.divide(sides[0], p),
            1 => {
                let on = turns.iter().position(|turn| *turn == Ordering::Equal).unwrap_or(0);
                self.halve(sides[on], p);
            }
            // Exactly in a corner, or in a triangle without an area
            _ => return Some(NONE),
        }
        None
    }

    /// Adds a triangle and gives the number of its first side.
    fn push(&mut self, corners: [u32; 3]) -> u32 {
        let first = self.corners.len() as u32;
        self.corners.extend(corners);
        self.across.extend([NONE; 3]);
        self.fixed.extend([false; 3]);
        first
    }

    fn set(&mut self, first: u32, corners: [u32; 3], across: [(u32, bool); 3]) {
        for k in 0..3 {
            let side = first + k as u32;
            self.corners[side as usize] = corners[k];
            self.fixed[side as usize] = across[k].1;
            self.join(side, across[k].0);
        }
        for k in 0..3 {
            self.from[corners[k] as usize] = first + k as u32;
        }
    }

    fn beyond(&self, side: u32) -> (u32, bool) {
        (self.across[side as usize], self.fixed[side as usize])
    }

    /// One triangle becomes three around a point.
    fn divide(&mut self, side: u32, p: u32) {
        let first = side - side % 3;
        let [a, b, c] = [0, 1, 2].map(|k| self.corners[(first + k) as usize]);
        let old = [0, 1, 2].map(|k| self.beyond(first + k));
        let (two, three) = (self.push([b, c, p]), self.push([c, a, p]));
        self.set(first, [a, b, p], [old[0], (two + 2, false), (three + 1, false)]);
        self.set(two, [b, c, p], [old[1], (three + 2, false), (first + 1, false)]);
        self.set(three, [c, a, p], [old[2], (first + 2, false), (two + 1, false)]);
    }

    /// A side gets a point: the triangles beside it become two each.
    fn halve(&mut self, side: u32, p: u32) {
        let other = self.across[side as usize];
        let fixed = self.fixed[side as usize];
        let split = |net: &mut Flat, side: u32| {
            let ((a, b), c) = (net.ends(side), net.corners[before(side) as usize]);
            let (right, left) = (net.beyond(after(side)), net.beyond(before(side)));
            let first = side - side % 3;
            let new = net.push([p, b, c]);
            net.set(first, [a, p, c], [(NONE, fixed), (new + 2, false), left]);
            net.set(new, [p, b, c], [(NONE, fixed), right, (first + 1, false)]);
            (first, new)
        };
        let (ap, pb) = split(self, side);
        if other != NONE {
            // `split` moves sides of its own triangle only, and `other` is in the next one
            let (bp, pa) = split(self, other);
            self.join(ap, pa);
            self.join(pb, bp);
        }
    }

    /// The sides that start at a point.
    fn around(&self, point: u32) -> Vec<u32> {
        let start = self.from[point as usize];
        let mut sides = Vec::new();
        if start == NONE {
            return sides;
        }
        let mut side = start;
        loop {
            sides.push(side);
            let next = self.across[before(side) as usize];
            if next == start {
                return sides;
            }
            if next == NONE || sides.len() > self.corners.len() {
                break;
            }
            side = next;
        }
        let mut side = self.across[start as usize];
        while side != NONE && sides.len() <= self.corners.len() {
            side = after(side);
            sides.push(side);
            side = self.across[side as usize];
        }
        sides
    }

    fn side_between(&self, a: u32, b: u32) -> Option<u32> {
        for side in self.around(a) {
            if self.ends(side).1 == b {
                return Some(side);
            }
            if self.corners[before(side) as usize] == b {
                return Some(before(side));
            }
        }
        None
    }

    fn fix(&mut self, side: u32) {
        self.fixed[side as usize] = true;
        let other = self.across[side as usize];
        if other != NONE {
            self.fixed[other as usize] = true;
        }
    }

    /// Makes a line between two points a chain of sides that stay.
    fn tie(&mut self, pool: &mut Pool, a: u32, b: u32) -> Result<(), String> {
        let ends = [a, b].map(|point| self.local.get(&point).copied());
        // An end can lie on a stretch along which the border runs back and forth, where the face has no area. What of the
        // line is in the face is found in the next round, between the points that there are then.
        let [Some(a), Some(b)] = ends else { return Ok(()) };
        let mut open = vec![(a, b)];
        let mut left = None;
        // A line crosses each side once. Along sides that run nearly as it does, it could go to and fro without an end
        let mut steps = 2 * self.corners.len() + 100;
        while let Some((a, b)) = open.pop() {
            steps -= 1;
            if steps == 0 {
                return Err("a line in a face does not come to its end".to_string());
            }
            if a == b {
                continue;
            }
            if let Some(side) = self.side_between(a, b) {
                self.fix(side);
                continue;
            }
            match self.crossed(pool, a, b) {
                Ok(Way::Over(w)) => open.extend([(w, b), (a, w)]),
                Ok(Way::Through(sides)) => left = left.or(self.flip_away(sides, a, b).err()),
                Err(why) => left = left.or(Some(why)),
            }
        }
        left.map_or(Ok(()), Err)
    }

    /// What a line from `a` to `b` meets first: a point, or a side that has to stay; else all the sides that it crosses.
    fn crossed(&mut self, pool: &mut Pool, a: u32, b: u32) -> Result<Way, String> {
        let place = |net: &Flat, i: u32| pool.at(net.name[i as usize]);
        let (from, to) = (place(self, a), place(self, b));
        let near = |net: &Flat, w: u32| {
            let (far, t) = to_segment(place(net, w), from, to);
            w != a && w != b && far <= pool.reach && t > 0.0 && t < 1.0
        };
        let mut start = None;
        for side in self.around(a) {
            let (c, d) = (self.ends(side).1, self.corners[before(side) as usize]);
            for w in [c, d] {
                if near(self, w) || self.is_on(a, b, w) {
                    return Ok(Way::Over(w));
                }
            }
            if self.turn(a, b, c) == Ordering::Less && self.turn(a, b, d) == Ordering::Greater {
                start = Some(after(side));
            }
        }
        let gone = || {
            Err(format!(
                "a line in a face leaves it between {} {} {} and {} {} {}",
                from.x, from.y, from.z, to.x, to.y, to.z
            ))
        };
        let Some(mut side) = start else { return gone() };
        let mut sides = Vec::new();
        loop {
            // The side runs from the right of the line to its left
            let (c, d) = self.ends(side);
            if self.fixed[side as usize] {
                let (p, q) = (self.at[a as usize], self.at[b as usize]);
                let (r, s) = (self.at[c as usize], self.at[d as usize]);
                let flat = |v: Vec3| Vec2::new(v.x, v.y);
                let (way, other) = (flat(q - p), flat(s - r));
                let t = flat(r - p).cross(other) / way.cross(other);
                let number = pool.number(from + (to - from) * t.clamp(0.0, 1.0));
                if let Some(&known) = self.local.get(&number) {
                    // The crossing lies in a point of the net; the line cannot come back to its own ends
                    let known = if known == a || known == b {
                        let far = |w: u32| to_segment(pool.at(self.name[w as usize]), from, to).0;
                        if far(c) <= far(d) { c } else { d }
                    } else {
                        known
                    };
                    return Ok(Way::Over(known));
                }
                let w = self.add(pool, number);
                self.halve(side, w);
                return Ok(Way::Over(w));
            }
            sides.push((c, d));
            let next = self.across[side as usize];
            if next == NONE || sides.len() > self.corners.len() {
                return gone();
            }
            let w = self.corners[before(next) as usize];
            if w == b {
                return Ok(Way::Through(sides));
            }
            if near(self, w) || self.is_on(a, b, w) {
                return Ok(Way::Over(w));
            }
            side = if self.turn(a, b, w) == Ordering::Greater { after(next) } else { before(next) };
        }
    }

    /// Does a point lie exactly between two others?
    fn is_on(&self, a: u32, b: u32, w: u32) -> bool {
        if w == a || w == b || self.turn(a, b, w) != Ordering::Equal {
            return false;
        }
        let [a, b, w] = [a, b, w].map(|i| self.at[i as usize]);
        let along = (w.x - a.x) * (b.x - a.x) + (w.y - a.y) * (b.y - a.y);
        along > 0.0 && along < (b.x - a.x).powi(2) + (b.y - a.y).powi(2)
    }

    /// Flips the sides that cross a line until the line itself is a side (S. W. Sloan, 1993).
    fn flip_away(&mut self, sides: Vec<(u32, u32)>, a: u32, b: u32) -> Result<(), String> {
        let limit = FLIPS * (sides.len() + 10);
        let mut waiting: std::collections::VecDeque<(u32, u32)> = sides.into();
        let mut count = 0;
        while let Some((c, d)) = waiting.pop_front() {
            count += 1;
            if count > limit {
                return Err("a line cannot become a side of the triangles in its face".to_string());
            }
            let Some(side) = self.side_between(c, d) else { continue };
            let other = self.across[side as usize];
            let (from, to) = self.ends(side);
            if other == NONE {
                return Err("a line in a face runs along its border".to_string());
            }
            let (e, f) = (self.corners[before(side) as usize], self.corners[before(other) as usize]);
            if self.turn(f, to, e) != Ordering::Greater || self.turn(e, from, f) != Ordering::Greater {
                waiting.push_back((c, d));
                continue;
            }
            self.flip(side);
            let crosses = |x: u32, y: u32| {
                let turns = (self.turn(a, b, x), self.turn(a, b, y));
                matches!(turns, (Ordering::Less, Ordering::Greater) | (Ordering::Greater, Ordering::Less))
            };
            if ![e, f].iter().any(|&w| w == a || w == b) && crosses(e, f) {
                waiting.push_back((e, f));
            }
        }
        match self.side_between(a, b) {
            Some(side) => {
                self.fix(side);
                Ok(())
            }
            None => Err("a line in a face got lost among its triangles".to_string()),
        }
    }

    /// The side a b with the triangles a b c and b a d becomes d c.
    fn flip(&mut self, side: u32) {
        let other = self.across[side as usize];
        let ((a, b), c, d) =
            (self.ends(side), self.corners[before(side) as usize], self.corners[before(other) as usize]);
        let (bc, ca) = (self.beyond(after(side)), self.beyond(before(side)));
        let (ad, db) = (self.beyond(after(other)), self.beyond(before(other)));
        let (one, two) = (side - side % 3, other - other % 3);
        self.set(one, [d, b, c], [db, bc, (two + 1, false)]);
        self.set(two, [a, d, c], [ad, (one + 2, false), ca]);
    }

    /// Flips sides until the triangles are the ones that the points and the fixed sides alone decide.
    fn improve(&mut self, pool: &Pool) {
        let mut open: Vec<u32> = (0..self.corners.len() as u32).rev().collect();
        let mut left = FLIPS * (self.corners.len() + 10);
        while let Some(side) = open.pop() {
            let other = self.across[side as usize];
            if other == NONE || self.fixed[side as usize] || !self.better_flipped(pool, side, other) {
                continue;
            }
            self.flip(side);
            let (one, two) = (side - side % 3, other - other % 3);
            open.extend([one, one + 1, two, two + 2]);
            left -= 1;
            if left == 0 {
                return;
            }
        }
    }

    fn better_flipped(&self, pool: &Pool, side: u32, other: u32) -> bool {
        let ((a, b), c, d) =
            (self.ends(side), self.corners[before(side) as usize], self.corners[before(other) as usize]);
        if self.turn(d, b, c) != Ordering::Greater || self.turn(c, a, d) != Ordering::Greater {
            return false;
        }
        if self.turn(a, b, c) != Ordering::Greater || self.turn(b, a, d) != Ordering::Greater {
            return true;
        }
        // A side that passes a point within the reach would be divided there in the next round, and so on for ever
        let place = |i: u32| pool.at(self.name[i as usize]);
        let passes = |from: u32, to: u32, point: u32| {
            let (far, t) = to_segment(place(point), place(from), place(to));
            far <= BESIDE * pool.reach && t > 0.0 && t < 1.0
        };
        let (now, then) = (passes(a, b, c) || passes(a, b, d), passes(c, d, a) || passes(c, d, b));
        if now != then {
            return now;
        }
        let at = |i: u32| self.at[i as usize];
        match side_of_plane(at(a), at(b), at(c), at(d)) {
            Ordering::Less => true,
            Ordering::Greater => false,
            Ordering::Equal => {
                let name = |i: u32| self.name[i as usize];
                name(c).min(name(d)) < name(a).min(name(b))
            }
        }
    }

    fn triangles(&self) -> Vec<[u32; 3]> {
        let named = self.corners.as_chunks::<3>().0.iter().map(|t| t.map(|i| self.name[i as usize]));
        named.map(|[a, b, c]| if self.mirrored { [a, c, b] } else { [a, b, c] }).collect()
    }
}

enum Way {
    /// It has to go over this point.
    Over(u32),
    /// It crosses these sides, each given by its ends.
    Through(Vec<(u32, u32)>),
}
