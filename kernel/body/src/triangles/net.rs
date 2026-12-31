// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles that hang together on the flat map of a face, and the small changes from which every net is made: a side is
//! divided or turned, a point is moved or drawn into its neighbour.
//!
//! Side `3 * t + k` runs from corner k of triangle t to the next one. Points on the borders never move or vanish.

use super::chart::Chart;
use super::found::off;
use super::wanted::size;
use crate::faces::sheet::Sheet;
use geom::Surface;
use num::{Error, Result, Vec2, Vec3};
use std::collections::HashMap;

/// Stands for "none" where the number of a side or a point is expected.
pub(super) const NONE: u32 = u32::MAX;
/// Triangles of a net with fewer corners than this around a point are looked at one by one.
const RING: usize = 4096;
/// Turning a side has to make the two angles that look at it smaller by this much.
const TURN: f64 = 1e-6;
/// A triangle has folded over when the cosine between it and its normals is less than this.
const FOLDED: f64 = 0.05;

/// A corner of the net.
#[derive(Clone, Copy, Debug)]
pub(super) struct Dot {
    pub place: Vec3,
    /// Of the exact surface, on its own side; zero where it has none.
    pub normal: Vec3,
    /// How long a side may be here.
    pub step: f64,
    /// Its number among the points of the edges, or `NONE` for a point of the face alone.
    pub number: u32,
    /// It stays where it is.
    pub fixed: bool,
    /// A side that begins here.
    pub side: u32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Tile {
    pub dots: [u32; 3],
    /// The corners on the map. Beyond a bridge the neighbour has the same corners somewhere else.
    pub at: [Vec2; 3],
    /// The same side seen from the triangle behind it.
    pub beyond: [u32; 3],
}

pub(super) struct Net<'a> {
    pub sheet: &'a Sheet<'a>,
    pub dots: Vec<Dot>,
    /// Those that vanished have `NONE` as their first corner.
    pub tiles: Vec<Tile>,
    surface: &'a Surface,
    /// The tip of a cone with a ring of points around it: the triangles there keep their sides. `NONE` without one.
    pub tip: u32,
    /// After how much the map comes back to the same place, 0 where it does not.
    period: [f64; 2],
    /// A way across the surface bends unevenly, so its quarters are looked at too.
    uneven: bool,
}

pub(super) fn next(side: u32) -> u32 {
    if side % 3 == 2 { side - 2 } else { side + 1 }
}

pub(super) fn before(side: u32) -> u32 {
    if side.is_multiple_of(3) { side + 2 } else { side - 1 }
}

/// The direction of a triangle, as long as its shape is good: 1 when all sides are equally long, 0 without height.
pub(super) fn spread([a, b, c]: [Vec3; 3]) -> Vec3 {
    let (ab, bc, ca) = (b - a, c - b, a - c);
    ab.cross(bc) * (12f64.sqrt() / (ab.dot(ab) + bc.dot(bc) + ca.dot(ca)).max(f64::MIN_POSITIVE))
}

/// The cotangent of the angle at `tip` in the triangle with these ends.
fn cotangent(tip: Vec3, a: Vec3, b: Vec3) -> f64 {
    let (a, b) = (a - tip, b - tip);
    a.dot(b) / size(a.cross(b)).max(f64::MIN_POSITIVE)
}

impl<'a> Net<'a> {
    /// The area that the borders enclose, cut into triangles between their points. `None` when the borders cross.
    pub fn new(chart: &'a Chart<'a>, points: &[Vec3], surface: &'a Surface) -> Result<Option<Net<'a>>> {
        let (sheet, outline) = (&chart.sheet, &chart.outline);
        let Some(cut) = area2d::triangulate_within(&outline.at, &outline.loops, 1e-9)? else { return Ok(None) };
        let mut dots: Vec<Dot> = Vec::with_capacity(outline.at.len());
        let mut by_number: HashMap<u32, u32> = HashMap::with_capacity(outline.at.len());
        // The place of an outline that is on no border has a number of its own
        let dot_of: Vec<u32> = outline
            .at
            .iter()
            .zip(&outline.points)
            .map(|(at, &number)| {
                *by_number.entry(number).or_insert_with(|| {
                    let (foot, normal) = sheet.point(*at);
                    let own = points.get(number as usize);
                    dots.push(Dot {
                        place: own.copied().unwrap_or(foot),
                        normal: normal.unwrap_or(Vec3::ZERO),
                        step: f64::INFINITY,
                        number: if own.is_some() { number } else { NONE },
                        fixed: own.is_some(),
                        side: NONE,
                    });
                    dots.len() as u32 - 1
                })
            })
            .collect();
        let mut tiles: Vec<Tile> = Vec::with_capacity(cut.len());
        let mut sides: Vec<([u32; 2], u32)> = Vec::with_capacity(3 * cut.len());
        for corners in &cut {
            let number = tiles.len() as u32 * 3;
            for k in 0..3 {
                sides.push(([corners[k], corners[(k + 1) % 3]], number + k as u32));
                dots[dot_of[corners[k] as usize] as usize].side = number + k as u32;
            }
            tiles.push(Tile {
                dots: corners.map(|i| dot_of[i as usize]),
                at: corners.map(|i| outline.at[i as usize]),
                beyond: [NONE; 3],
            });
        }
        sides.sort_unstable();
        let find = |ends: [u32; 2]| sides.binary_search_by_key(&ends, |side| side.0).ok().map(|i| sides[i].1);
        for &([a, b], side) in &sides {
            if let Some(other) = find([b, a]) {
                tiles[side as usize / 3].beyond[side as usize % 3] = other;
            }
        }
        for [one, other] in &outline.bridges {
            let (Some(one), Some(other)) = (find(*one), find(*other)) else {
                return Err(Error::broken("a bridge between two borders of a face got lost"));
            };
            tiles[one as usize / 3].beyond[one as usize % 3] = other;
            tiles[other as usize / 3].beyond[other as usize % 3] = one;
        }
        let uneven = matches!(surface, Surface::Cone { .. } | Surface::Torus { .. } | Surface::Spline(_));
        let mut net = Net { sheet, dots, tiles, surface, tip: NONE, period: sheet.period(), uneven };
        if let Some(tip) = chart.tip {
            net.insert(Vec2::ZERO, tip);
        }
        Ok(Some(net))
    }

    pub fn beyond(&self, side: u32) -> u32 {
        self.tiles[side as usize / 3].beyond[side as usize % 3]
    }

    pub fn from(&self, side: u32) -> u32 {
        self.tiles[side as usize / 3].dots[side as usize % 3]
    }

    pub fn is_there(&self, tile: u32) -> bool {
        self.tiles[tile as usize].dots[0] != NONE
    }

    pub fn place(&self, dot: u32) -> Vec3 {
        self.dots[dot as usize].place
    }

    pub fn ends(&self, side: u32) -> [u32; 2] {
        [self.from(side), self.from(next(side))]
    }

    pub fn length(&self, side: u32) -> f64 {
        let [a, b] = self.ends(side);
        size(self.place(b) - self.place(a))
    }

    pub fn at(&self, side: u32) -> Vec2 {
        self.tiles[side as usize / 3].at[side as usize % 3]
    }

    /// What has to be added to the places of the triangle behind a side to bring them onto the map of this one.
    fn shift(&self, side: u32) -> Vec2 {
        let other = self.beyond(side);
        let (a, b) = (self.at(side) - self.at(next(other)), self.at(next(side)) - self.at(other));
        if a == Vec2::ZERO && b == Vec2::ZERO { Vec2::ZERO } else { (a + b) * 0.5 }
    }

    fn link(&mut self, one: u32, other: u32) {
        if one != NONE {
            self.tiles[one as usize / 3].beyond[one as usize % 3] = other;
        }
        if other != NONE {
            self.tiles[other as usize / 3].beyond[other as usize % 3] = one;
        }
    }

    /// Whether these corners go counter-clockwise when seen against the normals there, and how good their shape is.
    pub fn shape(&self, corners: [u32; 3]) -> f64 {
        self.shape_at(corners.map(|dot| (self.place(dot), self.dots[dot as usize].normal)))
    }

    /// Whether a point in the middle of a side makes a bad triangle, worse than those that lie there now.
    pub fn spoils(&self, side: u32) -> bool {
        const BAD: f64 = 0.1;
        let corner = |dot: u32| (self.place(dot), self.dots[dot as usize].normal);
        let [a, b] = self.ends(side).map(corner);
        let middle = ((a.0 + b.0) * 0.5, a.1 + b.1);
        [side, self.beyond(side)].into_iter().filter(|side| *side != NONE).any(|side| {
            let tip = corner(self.from(before(side)));
            let [a, b] = self.ends(side).map(corner);
            // A needle is divided along its long sides
            let longest = size(tip.0 - a.0).max(size(tip.0 - b.0));
            if size(b.0 - a.0) > 0.7 * longest {
                return false;
            }
            let new = self.shape_at([a, middle, tip]).min(self.shape_at([middle, b, tip]));
            new < BAD && new < self.shape_at([a, b, tip])
        })
    }

    fn shape_at(&self, corners: [(Vec3, Vec3); 3]) -> f64 {
        let [a, b, c] = corners;
        let up = a.1 + b.1 + c.1;
        let way = spread([a.0, b.0, c.0]);
        let long = size(up);
        if long > 1e-9 { way.dot(up) / long } else { 0.0 }
    }

    /// Whether a triangle looks the wrong way, or almost so.
    pub fn is_folded(&self, corners: [u32; 3]) -> bool {
        if let Sheet::Flat(_) = self.sheet {
            return false;
        }
        let [a, b, c] = corners.map(|dot| self.place(dot));
        let up = corners.iter().fold(Vec3::ZERO, |sum, dot| sum + self.dots[*dot as usize].normal);
        let way = (b - a).cross(c - a);
        way.dot(up) <= FOLDED * size(way) * size(up)
    }

    /// How far the surface lies from the straight way between two corners, and how much its normal turns.
    pub fn way(&self, side: u32) -> (f64, f64) {
        let [a, b] = self.ends(side);
        self.way_between([a, b], [self.at(side), self.at(next(side))])
    }

    fn way_between(&self, [a, b]: [u32; 2], at: [Vec2; 2]) -> (f64, f64) {
        let (a, b) = (&self.dots[a as usize], &self.dots[b as usize]);
        if let Sheet::Flat(_) = self.sheet {
            return (0.0, 0.0);
        }
        let off = |part: f64| self.off(at[0] + (at[1] - at[0]) * part, a.place + (b.place - a.place) * part);
        let mut far = off(0.5);
        if self.uneven {
            far = far.max(off(0.25)).max(off(0.75));
        }
        let turn = if a.normal == Vec3::ZERO || b.normal == Vec3::ZERO {
            0.0
        } else {
            size(a.normal.cross(b.normal)).atan2(a.normal.dot(b.normal))
        };
        (far, turn)
    }

    /// How far a place beside the surface is from it, given about where on the map.
    fn off(&self, at: Vec2, p: Vec3) -> f64 {
        match self.surface {
            Surface::Spline(_) => off(self.surface, self.sheet.parameters(at), p),
            _ => off(self.surface, [0.0; 2], p),
        }
    }

    /// How far the surface lies from the inside of a triangle: from its middle, and from more places when that may be
    /// more than `most`.
    pub fn middle(&self, tile: u32, most: f64) -> f64 {
        if let Sheet::Flat(_) = self.sheet {
            return 0.0;
        }
        let t = &self.tiles[tile as usize];
        let [a, b, c] = t.dots.map(|dot| self.place(dot));
        let at = |s: f64, r: f64| {
            let q = 1.0 - s - r;
            self.off(t.at[0] * q + t.at[1] * s + t.at[2] * r, a * q + b * s + c * r)
        };
        let mut far = at(1.0 / 3.0, 1.0 / 3.0);
        if far > 0.5 * most && far <= most {
            const PARTS: i32 = 8;
            for i in 1..PARTS {
                for j in 1..PARTS - i {
                    far = far.max(at(f64::from(i) / f64::from(PARTS), f64::from(j) / f64::from(PARTS)));
                }
            }
        }
        far
    }

    fn put(&mut self, at: Vec2, step: f64, side: u32) -> u32 {
        let (place, normal) = self.sheet.point(at);
        let normal = normal.unwrap_or(Vec3::ZERO);
        self.dots.push(Dot { place, normal, step, number: NONE, fixed: false, side });
        self.dots.len() as u32 - 1
    }

    /// Puts a new point on a side that has a triangle on both sides, and gives its number.
    pub fn divide(&mut self, side: u32) -> u32 {
        let other = self.beyond(side);
        let [a, b] = self.ends(side);
        let at = (self.at(side) + self.at(next(side))) * 0.5;
        let shift = self.shift(side);
        let step = (self.dots[a as usize].step + self.dots[b as usize].step) * 0.5;
        let dot = self.put(at, step, NONE);
        self.divide_at(side, other, dot, at, at - shift);
        dot
    }

    fn divide_at(&mut self, side: u32, other: u32, dot: u32, at: Vec2, there: Vec2) {
        // Each triangle keeps the part at the beginning of its side, and a new one gets the rest
        let near = self.halve(side, dot, at);
        let far = self.halve(other, dot, there);
        self.link(side, far);
        self.link(other, near);
        self.dots[dot as usize].side = near;
    }

    /// Cuts one triangle from the middle of a side to the opposite corner. The answer is the new side from the middle
    /// to the end of the old one.
    fn halve(&mut self, side: u32, dot: u32, at: Vec2) -> u32 {
        let (index, k) = (side as usize / 3, side as usize % 3);
        let (k1, k2) = ((k + 1) % 3, (k + 2) % 3);
        let old = self.tiles[index];
        let new = self.tiles.len() as u32 * 3;
        let own_side = 3 * index as u32 + k1 as u32;
        self.tiles.push(Tile {
            dots: [dot, old.dots[k1], old.dots[k2]],
            at: [at, old.at[k1], old.at[k2]],
            beyond: [NONE; 3],
        });
        let own = &mut self.tiles[index];
        (own.dots[k1], own.at[k1]) = (dot, at);
        let behind = if old.beyond[k1] == own_side { new + 1 } else { old.beyond[k1] };
        self.link(new + 1, behind);
        self.link(new + 2, own_side);
        self.dots[old.dots[k1] as usize].side = new + 1;
        self.dots[old.dots[k2] as usize].side = new + 2;
        self.dots[old.dots[k] as usize].side = side;
        new
    }

    /// Puts a point into the middle of a triangle.
    pub fn insert_middle(&mut self, tile: u32) -> u32 {
        let t = self.tiles[tile as usize];
        let step = t.dots.iter().map(|dot| self.dots[*dot as usize].step).fold(f64::INFINITY, f64::min);
        let at = (t.at[0] + t.at[1] + t.at[2]) * (1.0 / 3.0);
        let dot = self.put(at, step, NONE);
        self.cut_in_three(tile, dot, at);
        dot
    }

    fn cut_in_three(&mut self, tile: u32, dot: u32, at: Vec2) {
        let t = self.tiles[tile as usize];
        let first = self.tiles.len() as u32 * 3;
        let numbers = [3 * tile, first, first + 3];
        for k in 0..3 {
            let l = (k + 1) % 3;
            let part = Tile { dots: [t.dots[k], t.dots[l], dot], at: [t.at[k], t.at[l], at], beyond: [NONE; 3] };
            if k == 0 { self.tiles[tile as usize] = part } else { self.tiles.push(part) }
        }
        for k in 0..3 {
            self.link(numbers[k], t.beyond[k]);
            self.link(numbers[k] + 1, numbers[(k + 1) % 3] + 2);
            self.dots[t.dots[k] as usize].side = numbers[k];
        }
        self.dots[dot as usize].side = numbers[0] + 2;
    }

    /// Puts a point that has to stay into the area. False when it lies outside or on a border.
    pub fn insert(&mut self, at: Vec2, place: Vec3) -> bool {
        let side = |t: &Tile, k: usize| (t.at[(k + 1) % 3] - t.at[k]).cross(at - t.at[k]);
        let scale = |t: &Tile, k: usize| {
            let way = t.at[(k + 1) % 3] - t.at[k];
            way.dot(way)
        };
        let inside = |t: &Tile| t.dots[0] != NONE && (0..3).all(|k| side(t, k) >= -1e-12 * scale(t, k));
        let Some(index) = self.tiles.iter().position(inside) else { return false };
        let t = self.tiles[index];
        if let Some(k) = (0..3).find(|k| size(self.place(t.dots[*k]) - place) < 1e-6) {
            self.dots[t.dots[k] as usize].fixed = true;
            return true;
        }
        let normal = self.sheet.point(at).1.unwrap_or(Vec3::ZERO);
        let on = (0..3).find(|k| side(&t, *k) <= 1e-9 * scale(&t, *k));
        let one = on.map(|k| 3 * index as u32 + k as u32);
        if one.is_some_and(|side| self.beyond(side) == NONE) {
            return false;
        }
        self.dots.push(Dot { place, normal, step: f64::INFINITY, number: NONE, fixed: true, side: NONE });
        let dot = self.dots.len() as u32 - 1;
        match one {
            Some(side) => {
                let (other, shift) = (self.beyond(side), self.shift(side));
                self.divide_at(side, other, dot, at, at - shift);
            }
            None => self.cut_in_three(index as u32, dot, at),
        }
        true
    }

    /// The four corners around a side: its ends, the corner on this side and the one behind it, with their places on this
    /// map.
    fn around(&self, side: u32) -> ([u32; 4], [Vec2; 4]) {
        let other = self.beyond(side);
        let (c, d) = (before(side), before(other));
        let shift = self.shift(side);
        (
            [self.from(side), self.from(next(side)), self.from(c), self.from(d)],
            [self.at(side), self.at(next(side)), self.at(c), self.at(d) + shift],
        )
    }

    /// Whether the two triangles beside a side can have the other way across, and the shape of the worse one then.
    fn turned_shape(&self, side: u32) -> Option<f64> {
        let other = self.beyond(side);
        if other == NONE || other / 3 == side / 3 {
            return None;
        }
        let ([a, b, c, d], at) = self.around(side);
        if !self.is_convex([a, b, c, d], at) {
            return None;
        }
        let worst = self.shape([d, b, c]).min(self.shape([c, a, d]));
        (worst > 1e-6).then_some(worst)
    }

    /// Whether the way from the third to the fourth of these corners lies inside of both triangles on the map.
    fn is_convex(&self, [a, b, c, d]: [u32; 4], at: [Vec2; 4]) -> bool {
        let across = at[3] - at[2];
        let least = 1e-6 * across.dot(across);
        c != d
            && a != b
            && ![a, b, c, d].contains(&self.tip)
            && across.cross(at[1] - at[2]) > least
            && across.cross(at[0] - at[2]) < -least
    }

    /// Whether a side can go the other way across.
    pub fn can_turn(&self, side: u32) -> bool {
        self.turned_shape(side).is_some()
    }

    /// Turns a side without asking whether that is good.
    pub fn turn(&mut self, side: u32) {
        let other = self.beyond(side);
        let (from, to) = (side / 3, other / 3);
        let ([a, b, c, d], at) = self.around(side);
        // The outer sides: b c, c a on this side and a d, d b behind it
        let sides = [next(side), before(side), next(other), before(other)];
        let outer = sides.map(|side| self.beyond(side));
        // Triangles d b c and c a d; around the bridge of a narrow face the two can be neighbours twice
        let now = [3 * from + 1, 3 * to, 3 * to + 1, 3 * from];
        self.tiles[from as usize] = Tile { dots: [d, b, c], at: [at[3], at[1], at[2]], beyond: [NONE; 3] };
        self.tiles[to as usize] = Tile { dots: [c, a, d], at: [at[2], at[0], at[3]], beyond: [NONE; 3] };
        for (own, behind) in now.into_iter().zip(outer) {
            let behind = sides.iter().position(|s| *s == behind).map_or(behind, |i| now[i]);
            self.link(own, behind);
        }
        self.link(3 * from + 2, 3 * to + 2);
        self.dots[d as usize].side = 3 * from;
        self.dots[b as usize].side = 3 * from + 1;
        self.dots[c as usize].side = 3 * to;
        self.dots[a as usize].side = 3 * to + 1;
    }

    /// Turns a side when the other way across is closer to the surface, for one that is too far from it.
    pub fn turn_closer(&mut self, side: u32, off: f64) -> bool {
        let Some(worst) = self.turned_shape(side) else { return false };
        let ([_, _, c, d], at) = self.around(side);
        if worst < 0.02 || self.way_between([c, d], [at[2], at[3]]).0 > 0.7 * off {
            return false;
        }
        self.turn(side);
        true
    }

    /// Turns a side beside a triangle that looks the wrong way, if both look the right way then.
    pub fn unfold(&mut self, side: u32) -> bool {
        if self.turned_shape(side).is_none() {
            return false;
        }
        let ([a, b, c, d], _) = self.around(side);
        let good = !self.is_folded([d, b, c]) && !self.is_folded([c, a, d]);
        if good {
            self.turn(side);
        }
        good
    }

    /// Whether the surface turns so far between two corners that their distance says nothing about the way between them.
    fn is_far(&self, a: u32, on_a: Vec2, b: u32, on_b: Vec2) -> bool {
        let [one, other] = [a, b].map(|dot| self.dots[dot as usize].normal);
        let way = on_b - on_a;
        let round = |way: f64, period: f64| period > 0.0 && way.abs() > 0.2 * period;
        (one != Vec3::ZERO && other != Vec3::ZERO && one.dot(other) < 0.5)
            || round(way.x, self.period[0])
            || round(way.y, self.period[1])
    }

    /// Divides what goes far around a surface that comes back to itself: a side can lead once around it from a point to
    /// the same point, and has no length then.
    pub fn open_out(&mut self) {
        if self.period == [0.0; 2] {
            return;
        }
        let mut waiting: Vec<u32> = (0..3 * self.tiles.len() as u32).collect();
        self.even_out(&mut waiting, f64::INFINITY);
        // Each round halves the longest sides
        for _ in 0..12 {
            let mut far: Vec<(f64, u32, [u32; 2])> = Vec::new();
            for side in 0..3 * self.tiles.len() as u32 {
                let way = self.at(next(side)) - self.at(side);
                let is_far = [(way.x, self.period[0]), (way.y, self.period[1])]
                    .into_iter()
                    .any(|(way, period)| period > 0.0 && way.abs() > 0.34 * period);
                if is_far && self.beyond(side) != NONE && self.beyond(side) > side {
                    far.push((way.dot(way), side, self.ends(side)));
                }
            }
            if far.is_empty() {
                return;
            }
            far.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            for (_, side, ends) in far {
                if self.ends(side) != ends || self.beyond(side) == NONE {
                    continue;
                }
                let dot = self.divide(side);
                let mut ring = Vec::new();
                self.ring(dot, &mut ring);
                waiting.extend(ring.iter().map(|(side, _)| next(*side)));
                self.even_out(&mut waiting, f64::INFINITY);
            }
        }
    }

    /// Turns sides until each looks at its two opposite corners under angles of at most 180 degrees together: the
    /// triangles are then as even as these points allow (Delaunay's rule; Lawson 1977). No side goes farther than `most`
    /// from the surface by it.
    pub fn even_out(&mut self, waiting: &mut Vec<u32>, most: f64) {
        // Flat pieces come to an end by themselves; on a bent one the rule can go in circles
        let mut left = 64 + 16 * waiting.len();
        while let Some(side) = waiting.pop() {
            let other = self.beyond(side);
            if other == NONE || !self.is_there(side / 3) {
                continue;
            }
            let ([a, b, c, d], at) = self.around(side);
            // Where the surface turns far between the corners only the map says how they lie to each other
            if (1..4).any(|i| (0..i).any(|j| self.is_far([a, b, c, d][i], at[i], [a, b, c, d][j], at[j]))) {
                let [pa, pb, pc, pd] = at.map(|at| Vec3::new(at.x, at.y, 0.0));
                if cotangent(pc, pa, pb) + cotangent(pd, pa, pb) < -TURN && self.is_convex([a, b, c, d], at) {
                    if left == 0 {
                        waiting.clear();
                        return;
                    }
                    left -= 1;
                    self.turn(side);
                    let (from, to) = (side / 3, other / 3);
                    waiting.extend([3 * from, 3 * from + 1, 3 * to, 3 * to + 1]);
                }
                continue;
            }
            let [pa, pb, pc, pd] = [a, b, c, d].map(|dot| self.place(dot));
            if cotangent(pc, pa, pb) + cotangent(pd, pa, pb) >= -TURN {
                continue;
            }
            let Some(worst) = self.turned_shape(side) else { continue };
            let old = self.shape([a, b, c]).min(self.shape([b, a, d]));
            if worst < old * 0.5 {
                continue;
            }
            // A triangle that has turned over is worse than any distance: that is mended by dividing
            if !matches!(self.sheet, Sheet::Flat(_)) && !self.is_folded([a, b, c]) && !self.is_folded([b, a, d]) {
                let new = self.way_between([c, d], [at[2], at[3]]);
                if new.0 > most && new.0 > self.way(side).0 {
                    continue;
                }
            }
            if left == 0 {
                waiting.clear();
                return;
            }
            left -= 1;
            self.turn(side);
            let (from, to) = (side / 3, other / 3);
            waiting.extend([3 * from, 3 * from + 1, 3 * to, 3 * to + 1]);
        }
    }

    /// The sides that begin at a point, counter-clockwise, and for each what brings its triangle onto the map of the
    /// first. `None` for a point on a border.
    pub fn ring(&self, dot: u32, ring: &mut Vec<(u32, Vec2)>) -> bool {
        ring.clear();
        let first = self.dots[dot as usize].side;
        let (mut side, mut shift) = (first, Vec2::ZERO);
        loop {
            ring.push((side, shift));
            let back = before(side);
            let other = self.beyond(back);
            if other == NONE || ring.len() > RING {
                return false;
            }
            shift = shift + self.shift(back);
            side = other;
            if side == first {
                return true;
            }
        }
    }

    /// Moves a point to the middle of its neighbours if that makes the worst triangle around it better, or keeps it good.
    pub fn relax(&mut self, dot: u32, ring: &mut Vec<(u32, Vec2)>) -> bool {
        if self.dots[dot as usize].fixed || !self.ring(dot, ring) {
            return false;
        }
        let own = self.at(ring[0].0);
        let mut sum = Vec2::ZERO;
        for &(side, shift) in ring.iter() {
            sum = sum + self.at(next(side)) + shift;
        }
        let mut to = sum * (1.0 / ring.len() as f64);
        let shape_with = |net: &Net, corner: (Vec3, Vec3)| {
            ring.iter().fold(f64::INFINITY, |worst, &(side, _)| {
                let other = |side: u32| {
                    let dot = &net.dots[net.from(side) as usize];
                    (dot.place, dot.normal)
                };
                worst.min(net.shape_at([corner, other(next(side)), other(before(side))]))
            })
        };
        let old = &self.dots[dot as usize];
        let worst = shape_with(self, (old.place, old.normal));
        // How high the point stands above the sides of borders that it looks at, as a part of each one's length
        let above = |net: &Net, place: Vec3| {
            let borders = ring.iter().map(|&(side, _)| next(side)).filter(|side| net.beyond(*side) == NONE);
            let height = |side: u32| {
                let [a, b] = net.ends(side).map(|dot| net.place(dot));
                size((b - a).cross(place - a)) / (b - a).dot(b - a).max(f64::MIN_POSITIVE)
            };
            borders.map(height).fold(f64::INFINITY, f64::min)
        };
        let high = above(self, self.dots[dot as usize].place);
        for _ in 0..3 {
            let (place, normal) = self.sheet.point(to);
            let normal = normal.unwrap_or(Vec3::ZERO);
            let new = shape_with(self, (place, normal));
            let next_high = above(self, place);
            if (new > worst || new > 0.6) && (next_high > 0.3 || next_high >= high) {
                let moved = &mut self.dots[dot as usize];
                (moved.place, moved.normal) = (place, normal);
                for &(side, shift) in ring.iter() {
                    self.tiles[side as usize / 3].at[side as usize % 3] = to - shift;
                }
                return true;
            }
            to = (to + own) * 0.5;
        }
        false
    }

    /// Draws a point into the other end of a side that begins there. False when a triangle would turn over or become bad,
    /// with a shape below `least`, or a side longer than `longest` times what is allowed there.
    pub fn draw_in(&mut self, side: u32, longest: f64, least: f64, ring: &mut Vec<(u32, Vec2)>) -> bool {
        let [gone, stays] = self.ends(side);
        if self.dots[gone as usize].fixed || gone == stays {
            return false;
        }
        self.dots[gone as usize].side = side;
        if !self.ring(gone, ring) || ring.len() < 4 {
            return false;
        }
        let at = self.at(next(side));
        let around: Vec<u32> = ring.iter().map(|(side, _)| self.from(next(*side))).collect();
        let mut sorted = around.clone();
        sorted.sort_unstable();
        if sorted.windows(2).any(|pair| pair[0] == pair[1]) || sorted.contains(&gone) {
            return false;
        }
        // The two triangles beside the side vanish: the first of the ring and the last
        let last = ring.len() - 1;
        for i in 1..last {
            let [b, c] = [around[i], around[i + 1]];
            if self.shape([stays, b, c]) < least || self.is_folded([stays, b, c]) {
                return false;
            }
        }
        let to = &self.dots[stays as usize];
        for &b in &around[2..last] {
            let other = &self.dots[b as usize];
            // A side that is there already must not come a second time
            if size(other.place - to.place) > longest * to.step.min(other.step) || self.are_neighbours(stays, b) {
                return false;
            }
        }
        for &(side, shift) in &ring[1..last] {
            let tile = &mut self.tiles[side as usize / 3];
            (tile.dots[side as usize % 3], tile.at[side as usize % 3]) = (stays, at - shift);
        }
        for (dead, corner) in [(ring[0].0, around[1]), (ring[last].0, around[last])] {
            // The first has its outer sides behind the side, the last around it
            let (one, other) = (self.beyond(next(dead)), self.beyond(before(dead)));
            let one_there = if dead == ring[0].0 { one } else { self.beyond(dead) };
            let other_there = if dead == ring[0].0 { other } else { self.beyond(next(dead)) };
            self.link(one_there, other_there);
            // A corner that began its side in the vanished triangle needs another one
            for (dot, found) in [(corner, [one_there, other_there]), (stays, [one_there, other_there])] {
                for side in found.into_iter().filter(|side| *side != NONE) {
                    for side in [side, next(side)] {
                        if self.from(side) == dot {
                            self.dots[dot as usize].side = side;
                        }
                    }
                }
            }
        }
        for dead in [ring[0].0, ring[last].0] {
            self.tiles[dead as usize / 3].dots = [NONE; 3];
        }
        self.dots[gone as usize].side = NONE;
        true
    }

    fn are_neighbours(&self, a: u32, b: u32) -> bool {
        // Around a point of a border the way ends at both sides of it
        let first = self.dots[a as usize].side;
        for turn in 0..2 {
            let mut side = first;
            for _ in 0..RING {
                if self.from(next(side)) == b || self.from(before(side)) == b {
                    return true;
                }
                let go = if turn == 0 { self.beyond(before(side)) } else { self.beyond(side) };
                if go == NONE {
                    break;
                }
                side = if turn == 0 { go } else { next(go) };
                if side == first {
                    return false;
                }
            }
        }
        false
    }
}
