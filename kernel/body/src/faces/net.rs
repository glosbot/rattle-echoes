// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The triangles of one face: cut from its flat map, then divided and turned until they lie on the surface.

use super::outline::Outline;
use super::queue::{Long, Queue};
use super::sheet::Sheet;
use geom::DISTANCE;
use num::{Error, Result, Vec2, Vec3, side_of_line};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// A number with this bit is a point of the face alone, the others are points on edges of the body.
pub(super) const OWN: u32 = 1 << 31;
/// More triangles than this in one face are a `Limit`.
const MOST: usize = 4_000_000;
/// Two triangles that are too far from the surface are turned when that brings them closer by this much, in millimetres.
const CLOSER: f64 = 1e-4;
/// Two triangles that lie close enough are turned when the worse of them gets a better shape by this much.
const EVENER: f64 = 0.01;
/// A triangle on the map is flat when its height is less than this part of its longest side.
const FLAT: f64 = 0.02;
/// A triangle is folded over when twice its area, seen against the normal of the surface, is more than this part of the
/// square of its longest side. On a cone of two metres that is a fold of a fiftieth of a millimetre.
const FOLDED: f64 = 1e-5;

/// Three places on the map lie in one line when twice the area between them is less than this part of the square of the
/// longer side.
const IN_LINE: f64 = 1e-9;

/// A corner of an edge that is farther beside the surface than this, in millimetres, counts as it is. Closer ones differ
/// by rounding alone, and farther away than `DISTANCE` it is the file that is inexact.
const BESIDE: f64 = 1e-5;

/// The side of a triangle: its number times 4, plus 0, 1 or 2.
type Side = u32;
const NONE: Side = u32::MAX;

#[derive(Clone, Copy, Debug)]
struct Triangle {
    points: [u32; 3],
    /// The corners on the map. Beyond a bridge the neighbour has the same corners somewhere else.
    at: [Vec2; 3],
    /// Where the surface is there, or the corner itself where an older body has one a little beside its surface.
    foot: [Vec3; 3],
    /// Side k runs from corner k to the next one.
    beyond: [Side; 3],
    /// The straight ways between the corners, as soon as somebody asked for them.
    ways: [Option<Way>; 3],
    /// The value of `Net::shape`, as soon as somebody asked for it.
    shape: Option<f64>,
    /// Its middle was looked at and needs nothing.
    settled: bool,
}

impl Triangle {
    fn new(points: [u32; 3], at: [Vec2; 3], foot: [Vec3; 3]) -> Triangle {
        Triangle { points, at, foot, beyond: [NONE; 3], ways: [None; 3], shape: None, settled: false }
    }
}

/// What is known of the straight way between two places. Finding points of a spline surface takes nearly all of the time.
#[derive(Clone, Copy, Debug)]
struct Way {
    /// How far the surface lies from it.
    off: f64,
    /// How long it is along the surface, about.
    length: f64,
}

/// The finished triangles of a face, counter-clockwise when seen from the side to which the normal points.
#[derive(Clone, Debug, Default)]
pub(super) struct Facets {
    pub triangles: Vec<[u32; 3]>,
    /// The points of the face alone; `OWN` is the first of them.
    pub own: Vec<Vec3>,
}

pub(super) struct Net<'a> {
    sheet: &'a Sheet<'a>,
    triangles: Vec<Triangle>,
    own: Vec<Vec3>,
    /// Sides that may be too far from the surface, the longest first.
    waiting: Queue<Waiting>,
}

/// A finished net without its map. Cutting a long face on a spline surface takes seconds, dividing a few of its sides
/// afterwards does not.
#[derive(Debug)]
pub(super) struct Finished {
    triangles: Vec<Triangle>,
    own: Vec<Vec3>,
}

/// A side with its length and the points at its ends, by which one that has changed since is recognised.
#[derive(PartialEq)]
struct Waiting {
    length: f64,
    side: Side,
    ends: [u32; 2],
}

impl Eq for Waiting {}

impl Long for Waiting {
    fn length(&self) -> f64 {
        self.length
    }
}

impl PartialOrd for Waiting {
    fn partial_cmp(&self, other: &Waiting) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Waiting {
    fn cmp(&self, other: &Waiting) -> Ordering {
        self.length.total_cmp(&other.length).then(other.side.cmp(&self.side))
    }
}

/// Whether `d` lies inside of the circle through the corners of a triangle that runs counter-clockwise, and the other
/// way across the four corners is possible.
fn in_circle([a, b, c]: [Vec2; 3], d: Vec2) -> bool {
    let [a1, b1, c1] = [a - d, b - d, c - d];
    let square = |v: Vec2| v.dot(v);
    let inside = square(a1) * b1.cross(c1) + square(b1) * c1.cross(a1) + square(c1) * a1.cross(b1);
    let size = square(a1).max(square(b1)).max(square(c1));
    let across = d - c;
    let opens = |p: Vec2, way: f64| across.cross(p - c) * way > 1e-9 * across.dot(across);
    inside > 1e-9 * size * size && opens(b, 1.0) && opens(a, -1.0)
}

fn next(side: Side) -> Side {
    if side % 4 == 2 { side - 2 } else { side + 1 }
}

/// Which side is the longest on the map.
fn longest(t: &Triangle) -> usize {
    let long = |k: usize| (t.at[(k + 1) % 3] - t.at[k]).length();
    (1..3).fold(0, |best, k| if long(k) > long(best) { k } else { best })
}

impl<'a> Net<'a> {
    /// The area cut into triangles. `None` when its borders cross each other deeper than `under`. `places` are the
    /// points on edges by their numbers.
    pub fn new(
        sheet: &'a Sheet<'a>,
        outline: &Outline,
        places: &BTreeMap<u32, Vec3>,
        under: f64,
    ) -> Result<Option<Net<'a>>> {
        let Some(cut) = area2d::triangulate_within(&outline.at, &outline.loops, under)? else { return Ok(None) };
        // Three surfaces, two of which only touch, meet in an older body up to a facet's error beside their common place.
        // The facets there begin at that corner, so their distance from the surface counts from it, too.
        let foot = |(at, number): (&Vec2, &u32)| {
            let foot = sheet.foot(*at);
            let is_beside = |p: &&Vec3| (BESIDE..=DISTANCE).contains(&(**p - foot).length());
            places.get(number).filter(is_beside).copied().unwrap_or(foot)
        };
        let feet: Vec<Vec3> = outline.at.iter().zip(&outline.points).map(foot).collect();
        let mut triangles: Vec<Triangle> = Vec::with_capacity(cut.len() + outline.cells.len());
        let mut sides: Vec<([u32; 2], Side)> = Vec::with_capacity(3 * (cut.len() + outline.cells.len()));
        for corners in cut.iter().chain(&outline.cells) {
            let number = triangles.len() as u32 * 4;
            for k in 0..3 {
                sides.push(([corners[k], corners[(k + 1) % 3]], number + k as u32));
            }
            triangles.push(Triangle::new(
                corners.map(|i| outline.points[i as usize]),
                corners.map(|i| outline.at[i as usize]),
                corners.map(|i| feet[i as usize]),
            ));
        }
        sides.sort_unstable();
        let find = |ends: [u32; 2]| sides.binary_search_by_key(&ends, |side| side.0).ok().map(|i| sides[i].1);
        for &([a, b], side) in &sides {
            if let Some(other) = find([b, a]) {
                triangles[side as usize / 4].beyond[side as usize % 4] = other;
            }
        }
        for [one, other] in &outline.bridges {
            let (Some(one), Some(other)) = (find(*one), find(*other)) else {
                return Err(Error::broken("a bridge between two borders of a face got lost"));
            };
            triangles[one as usize / 4].beyond[one as usize % 4] = other;
            triangles[other as usize / 4].beyond[other as usize % 4] = one;
        }
        // Sides between two points of the face alone that still miss the other side of theirs, by these points
        let mut open: Vec<([u32; 2], Side)> = Vec::new();
        for (t, k) in (0..triangles.len()).flat_map(|t| (0..3).map(move |k| (t, k))) {
            let Triangle { points, beyond, .. } = &triangles[t];
            let ends = [points[k], points[(k + 1) % 3]];
            if beyond[k] == NONE && ends.iter().all(|end| *end >= OWN) && !outline.cells.is_empty() {
                open.push((ends, (4 * t + k) as u32));
            }
        }
        open.sort_unstable();
        for &([a, b], side) in &open {
            let Ok(other) = open.binary_search_by_key(&[b, a], |side| side.0) else {
                return Err(Error::broken("the grid of a face is open"));
            };
            triangles[side as usize / 4].beyond[side as usize % 4] = open[other].1;
        }
        let own = outline.own.clone();
        Ok(Some(Net { sheet, triangles, own, waiting: Queue::new() }))
    }

    fn of(&self, side: Side) -> (&Triangle, usize) {
        (&self.triangles[side as usize / 4], side as usize % 4)
    }

    fn put(&mut self, point: Vec3) -> u32 {
        self.own.push(point);
        OWN + (self.own.len() as u32 - 1)
    }

    /// The way between two places, whose points on the surface are known.
    fn way(&self, [a, b]: [Vec2; 2], [from, to]: [Vec3; 2]) -> Way {
        let place = |t: f64| a + (b - a) * t;
        let (middle, normal) = self.sheet.point(place(0.5));
        let long = (to - from).length();
        let away = |t: f64, point: Vec3| self.sheet.off(from + (to - from) * t, place(t), point, normal, long);
        let beside = [0.25, 0.75].map(|t| away(t, self.sheet.foot(place(t))));
        // Along the surface: on most of a ball the straight way between two far places is the shorter, the farther apart
        // they are
        let long = |way: Vec3| way.dot(way).sqrt();
        let length = long(middle - from) + long(to - middle);
        Way { off: away(0.5, middle).max(beside[0]).max(beside[1]), length }
    }

    fn way_of(&mut self, side: Side) -> Way {
        let (t, k) = self.of(side);
        let (l, other) = ((k + 1) % 3, t.beyond[k]);
        let way = t.ways[k].unwrap_or_else(|| self.way([t.at[k], t.at[l]], [t.foot[k], t.foot[l]]));
        for side in [side, other].into_iter().filter(|side| *side != NONE) {
            self.triangles[side as usize / 4].ways[side as usize % 4] = Some(way);
        }
        way
    }

    /// The four corners around a side: its ends, the corner on this side and the one behind it, on this map.
    fn around(&self, side: Side) -> Option<([u32; 4], [Vec2; 4], [Vec3; 4])> {
        let (t, k) = self.of(side);
        let other = t.beyond[k];
        if other == NONE {
            return None;
        }
        let (o, l) = self.of(other);
        let (k1, k2, l1, l2) = ((k + 1) % 3, (k + 2) % 3, (l + 1) % 3, (l + 2) % 3);
        // The other triangle has this side from its corner l1 back to l
        let shift = (t.at[k] - o.at[l1] + t.at[k1] - o.at[l]) * 0.5;
        let moved = if t.at[k] == o.at[l1] && t.at[k1] == o.at[l] { o.at[l2] } else { o.at[l2] + shift };
        Some((
            [t.points[k], t.points[k1], t.points[k2], o.points[l2]],
            [t.at[k], t.at[k1], t.at[k2], moved],
            [t.foot[k], t.foot[k1], t.foot[k2], o.foot[l2]],
        ))
    }

    fn wait(&mut self, side: Side) {
        let (t, k) = self.of(side);
        if t.beyond[k] == NONE {
            return;
        }
        let ends = [t.points[k], t.points[(k + 1) % 3]];
        let length = self.way_of(side).length;
        self.waiting.push(Waiting { length, side, ends });
    }

    /// Joins two sides from both.
    fn link(&mut self, one: Side, other: Side) {
        if one != NONE {
            self.triangles[one as usize / 4].beyond[one as usize % 4] = other;
        }
        if other != NONE {
            self.triangles[other as usize / 4].beyond[other as usize % 4] = one;
        }
    }

    /// The shape of a triangle on the surface: 1 when all sides are equally long, 0 when it has no height, negative when
    /// it is folded over.
    fn shape(&self, at: [Vec2; 3], foot: [Vec3; 3]) -> f64 {
        let normal = self.sheet.point((at[0] + at[1] + at[2]) * (1.0 / 3.0)).1;
        normal.map_or(0.0, |normal| Self::spread(foot).dot(normal))
    }

    /// The direction of a triangle. Its length is the shape that the triangle has where it lies flat on the surface;
    /// anywhere else its shape is worse.
    fn spread([a, b, c]: [Vec3; 3]) -> Vec3 {
        let (ab, bc, ca) = (b - a, c - b, a - c);
        ab.cross(bc) * (12.0f64.sqrt() / (ab.dot(ab) + bc.dot(bc) + ca.dot(ca)).max(f64::MIN_POSITIVE))
    }

    fn shape_of(&mut self, triangle: u32) -> f64 {
        let t = &self.triangles[triangle as usize];
        let shape = t.shape.unwrap_or_else(|| self.shape(t.at, t.foot));
        self.triangles[triangle as usize].shape = Some(shape);
        shape
    }

    /// Turns the side inside of its four corners when the other way across is better: closer to the surface as long as
    /// this one is too far away, and afterwards with triangles of a better shape. Each turn makes the sum of what is too
    /// far smaller, or leaves it and makes the worst shape better, so there is an end to it.
    fn turned(&mut self, side: Side) -> bool {
        let Some((points, at, foot)) = self.around(side) else { return false };
        let [a, b, c, d] = [0, 1, 2, 3];
        // Not when the four corners are nearly a triangle, as a side and the point that divided it: turning it back and
        // dividing it again would never end
        let across = at[d] - at[c];
        let least = 1e-4 * across.dot(across);
        let opens = |k: usize, way: f64| across.cross(at[k] - at[c]) * way > least;
        if points[c] == points[d] || !(opens(b, 1.0) && opens(a, -1.0)) {
            return false;
        }
        let other = self.of(side).0.beyond[side as usize % 4];
        let (from, to) = (side / 4, other / 4);
        let old = self.way_of(side).off;
        // What needs no new point of the surface is asked first
        let wanted = if old > DISTANCE { 0.0 } else { self.shape_of(from).min(self.shape_of(to)) + EVENER };
        let make = |way: [usize; 3]| Triangle::new(way.map(|i| points[i]), way.map(|i| at[i]), way.map(|i| foot[i]));
        // Sides: d b, b c, c d and c a, a d, d c
        let mut made = [make([d, b, c]), make([c, a, d])];
        if made.iter().any(|t| Self::spread(t.foot).length() <= wanted) {
            return false;
        }
        for t in &mut made {
            let shape = self.shape(t.at, t.foot);
            if shape <= wanted {
                return false;
            }
            t.shape = Some(shape);
        }
        let new = self.way([at[c], at[d]], [foot[c], foot[d]]);
        let closer = if old > DISTANCE { new.off.max(DISTANCE) < old - CLOSER } else { new.off <= DISTANCE };
        if !closer {
            return false;
        }
        self.swap(side, made, Some(new));
        true
    }

    /// Puts the two triangles beside a side the other way across their four corners, and notes their sides to be looked
    /// at. `made` are the two new ones and `new` what is known of the way between them.
    fn swap(&mut self, side: Side, mut made: [Triangle; 2], new: Option<Way>) {
        let other = self.of(side).0.beyond[side as usize % 4];
        let (from, to) = (side / 4, other / 4);
        let sides = [next(side), next(next(side)), next(other), next(next(other))];
        let outer = sides.map(|side| self.of(side).0.beyond[side as usize % 4]);
        let [bc, ca, ad, db] = sides.map(|side| self.of(side).0.ways[side as usize % 4]);
        (made[0].ways, made[1].ways) = ([db, bc, new], [ca, ad, new]);
        [self.triangles[from as usize], self.triangles[to as usize]] = made;
        self.link(4 * from, self.after(outer[3], side, other, [4 * from + 1, 4 * to, 4 * to + 1, 4 * from]));
        self.link(4 * from + 1, self.after(outer[0], side, other, [4 * from + 1, 4 * to, 4 * to + 1, 4 * from]));
        self.link(4 * to, self.after(outer[1], side, other, [4 * from + 1, 4 * to, 4 * to + 1, 4 * from]));
        self.link(4 * to + 1, self.after(outer[2], side, other, [4 * from + 1, 4 * to, 4 * to + 1, 4 * from]));
        self.link(4 * from + 2, 4 * to + 2);
        for s in [4 * from, 4 * from + 1, 4 * from + 2, 4 * to, 4 * to + 1] {
            self.wait(s);
        }
    }

    /// Where a side went that was an outer side of the two triangles beside `side` before they were turned: around the
    /// bridge of a narrow face the two can be neighbours twice. `now` holds the new places of the sides that followed
    /// `side` and `other`.
    fn after(&self, outer: Side, side: Side, other: Side, now: [Side; 4]) -> Side {
        let before = [next(side), next(next(side)), next(other), next(next(other))];
        before.iter().position(|s| *s == outer).map_or(outer, |i| now[i])
    }

    /// Puts a new point on a side that has a triangle on both sides.
    fn divide(&mut self, side: Side) -> Result<()> {
        let Some((_, at, _)) = self.around(side) else { return Ok(()) };
        let part = self.sheet.cut(at[0], at[1])?;
        let middle = at[0] + (at[1] - at[0]) * part;
        let foot = self.sheet.foot(middle);
        let point = self.put(foot);
        self.divide_at(side, point, middle, foot);
        Ok(())
    }

    /// Cuts the two triangles beside a side at the place `at` of the one that the side belongs to.
    fn divide_at(&mut self, side: Side, point: u32, at: Vec2, foot: Vec3) {
        let (t, k) = self.of(side);
        let (from, to, other) = (t.at[k], t.at[(k + 1) % 3], t.beyond[k]);
        let (o, l) = self.of(other);
        let l1 = (l + 1) % 3;
        let shift = (o.at[l1] - from + o.at[l] - to) * 0.5;
        let there = if o.at[l1] == from { at } else { at + shift };
        // Each triangle keeps the part at the beginning of its side, and a new one gets the rest
        let near = self.halve(side, point, at, foot);
        let far = self.halve(other, point, there, foot);
        self.link(side, far);
        self.link(other, near);
        self.wait_around(&[side / 4, near / 4, other / 4, far / 4]);
    }

    /// Divides a side that is too far from the surface. In a flat triangle beside it the longest side is divided instead:
    /// where the surface bends to both sides, a long way can be close to it and its parts are not. Then dividing the
    /// parts brings back the same triangle, flatter each time, without end.
    /// False when that longest side lies on a border of a surface that bends to both sides: it has to get closer points.
    fn split(&mut self, side: Side) -> Result<bool> {
        let (t, k) = self.of(side);
        for side in [side, t.beyond[k]] {
            let (t, k) = self.of(side);
            let ways = [0, 1, 2].map(|k| t.at[(k + 1) % 3] - t.at[k]);
            let squares = ways.map(|way| way.dot(way));
            let longest = (0..3).fold(k, |best, k| if squares[k] > squares[best] { k } else { best });
            if longest == k || ways[0].cross(ways[1]).abs() >= FLAT * squares[longest] {
                continue;
            }
            let other = t.beyond[longest];
            if other == NONE {
                // A wall that is straight in one way has no such places: the parts of a side are always closer
                if self.sheet.is_ruled() {
                    break;
                }
                return Ok(false);
            }
            self.divide(other)?;
            return Ok(true);
        }
        self.divide(side)?;
        Ok(true)
    }

    /// Puts every side of these triangles into the queue, one between two of them once.
    fn wait_around(&mut self, triangles: &[u32]) {
        for side in triangles.iter().flat_map(|t| 4 * t..4 * t + 3) {
            let other = self.of(side).0.beyond[side as usize % 4];
            if other > side || !triangles.contains(&(other / 4)) {
                self.wait(side);
            }
        }
    }

    /// Cuts one triangle from the middle of a side to the opposite corner. The answer is the new side from the middle
    /// to the end of the old one.
    fn halve(&mut self, side: Side, point: u32, at: Vec2, foot: Vec3) -> Side {
        let (index, k) = (side as usize / 4, side as usize % 4);
        let (k1, k2) = ((k + 1) % 3, (k + 2) % 3);
        let old = self.triangles[index];
        let new = self.triangles.len() as u32 * 4;
        let [mut own, mut rest] = [old, old].map(|t| Triangle::new(t.points, t.at, t.foot));
        rest.points = [point, old.points[k1], old.points[k2]];
        rest.at = [at, old.at[k1], old.at[k2]];
        rest.foot = [foot, old.foot[k1], old.foot[k2]];
        rest.ways[1] = old.ways[k1];
        self.triangles.push(rest);
        (own.points[k1], own.at[k1], own.foot[k1]) = (point, at, foot);
        (own.beyond, own.ways[k2]) = (old.beyond, old.ways[k2]);
        self.triangles[index] = own;
        let behind = if old.beyond[k1] == 4 * index as u32 + k1 as u32 { new + 1 } else { old.beyond[k1] };
        self.link(new + 1, behind);
        self.link(new + 2, 4 * index as u32 + k1 as u32);
        new
    }

    /// Puts a point into the area that is on no border, such as the tip of a cone.
    pub fn insert(&mut self, at: Vec2, point: Vec3) {
        let side = |t: &Triangle, k: usize| side_of_line(t.at[k], t.at[(k + 1) % 3], at);
        let inside = |t: &Triangle| (0..3).all(|k| side(t, k) != Ordering::Less);
        let Some(index) = self.triangles.iter().position(inside) else { return };
        let t = self.triangles[index];
        if t.at.contains(&at) {
            return;
        }
        let number = self.put(point);
        if let Some(k) = (0..3).find(|k| side(&t, *k) == Ordering::Equal) {
            let (one, other) = (4 * index as u32 + k as u32, t.beyond[k]);
            if other == NONE {
                return;
            }
            let near = self.halve(one, number, at, point);
            let far = self.halve(other, number, at, point);
            self.link(one, far);
            self.link(other, near);
            self.wait_around(&[one / 4, near / 4, other / 4, far / 4]);
            return;
        }
        let first = self.triangles.len() as u32 * 4;
        let numbers = [4 * index as u32, first, first + 4];
        for k in 0..3 {
            let l = (k + 1) % 3;
            let part = Triangle::new(
                [t.points[k], t.points[l], number],
                [t.at[k], t.at[l], at],
                [t.foot[k], t.foot[l], point],
            );
            if k == 0 { self.triangles[index] = part } else { self.triangles.push(part) }
        }
        for k in 0..3 {
            self.link(numbers[k], t.beyond[k]);
            self.link(numbers[k] + 1, numbers[(k + 1) % 3] + 2);
        }
        self.wait_around(&numbers.map(|side| side / 4));
    }

    /// Puts a point of the surface into the area, unless a border passes it closer than `clear`: a triangle between the two
    /// would have no width.
    pub fn insert_beside(&mut self, at: Vec2, point: Vec3, clear: f64) {
        let is_far = |t: &Triangle| {
            (0..3).filter(|&k| t.beyond[k] == NONE).all(|k| {
                let (a, b) = (t.foot[k], t.foot[(k + 1) % 3]);
                let along = b - a;
                let part = ((point - a).dot(along) / along.dot(along).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
                (a + along * part - point).length() > clear
            })
        };
        if !self.triangles.iter().all(is_far) {
            return;
        }
        // How far a place lies to the left of a side. Far from the middle the map of a ball is much larger than the ball
        let (step, near) = (Vec2::new(clear, 0.0), self.sheet.foot(at));
        let clear = clear * (clear / (self.sheet.foot(at + step) - near).length().max(f64::MIN_POSITIVE)).max(1.0);
        let left = |a: Vec2, b: Vec2, p: Vec2| (b - a).cross(p - a) / (b - a).length().max(f64::MIN_POSITIVE);
        let sides = |t: &Triangle| [0, 1, 2].map(|k| left(t.at[k], t.at[(k + 1) % 3], at));
        let Some(index) = self.triangles.iter().position(|t| sides(t).iter().all(|far| *far >= 0.0)) else { return };
        let t = self.triangles[index];
        if t.at.iter().any(|corner| (*corner - at).length() <= clear) {
            return;
        }
        let far = sides(&t);
        let Some(k) = (0..3).find(|&k| far[k] <= clear) else { return self.insert(at, point) };
        // On a side or almost: the side is divided. The other triangle can lie on the next copy of the map
        let side = 4 * index as u32 + k as u32;
        let Some((_, [a, b, c, d], _)) = self.around(side) else { return };
        if [(b, c), (c, a), (a, d), (d, b)].iter().any(|&(from, to)| left(from, to, at) <= clear) {
            return;
        }
        let number = self.put(point);
        self.divide_at(side, number, at, point);
    }

    /// Divides and turns until every triangle lies within `DISTANCE` of the surface. False when that needs closer points
    /// on a border.
    pub fn refine(&mut self) -> Result<bool> {
        for side in (0..self.triangles.len() as u32).flat_map(|t| 4 * t..4 * t + 3) {
            if self.of(side).0.beyond[side as usize % 4] > side {
                self.wait(side);
            }
        }
        self.unwind()?;
        loop {
            while let Some(Waiting { side, ends, .. }) = self.waiting.pop() {
                let (t, k) = self.of(side);
                if [t.points[k], t.points[(k + 1) % 3]] != ends || t.beyond[k] == NONE || self.turned(side) {
                    continue;
                }
                if self.way_of(side).off > DISTANCE {
                    if !self.split(side)? {
                        return Ok(false);
                    }
                    self.not_too_many()?;
                }
            }
            // The sides are fine. The middle of a triangle may still be off
            let before = self.triangles.len();
            for index in 0..before {
                if !self.triangles[index].settled && !self.settle_middle(index)? {
                    return Ok(false);
                }
                self.not_too_many()?;
            }
            if self.triangles.len() == before {
                return Ok(true);
            }
        }
    }

    /// Divides every side on whose way the surface winds, before the surface is asked about any shape: between corners
    /// that are whole turns apart a triangle has none by which to choose. The corners on the two ends of a long tube are
    /// joined by thin triangles from one end to the other, so after each new point the sides around it are turned until no
    /// triangle has another corner inside of its circle on the map (Delaunay).
    fn unwind(&mut self) -> Result<()> {
        let mut index = 0;
        while index < self.triangles.len() {
            let t = self.triangles[index];
            let long = |k: usize| (t.at[(k + 1) % 3] - t.at[k]).length();
            let winds = |k: &usize| t.beyond[*k] != NONE && self.sheet.winds(t.at[*k], t.at[(*k + 1) % 3]);
            let Some(k) = (0..3).filter(winds).max_by(|a, b| long(*a).total_cmp(&long(*b))) else {
                index += 1;
                continue;
            };
            let first = self.triangles.len();
            self.divide(4 * index as u32 + k as u32)?;
            self.not_too_many()?;
            let changed: Vec<u32> = (first as u32..self.triangles.len() as u32).chain([index as u32]).collect();
            index = index.min(self.even(changed));
        }
        Ok(())
    }

    /// Turns sides around these triangles until the map is as Delaunay wants it. The answer is the first triangle that
    /// has changed.
    fn even(&mut self, mut changed: Vec<u32>) -> usize {
        let mut first = changed.iter().copied().min().unwrap_or(0);
        // Each turn makes the smallest angle larger, so there is an end; the number only guards against rounding
        let mut turns = 8 * self.triangles.len();
        while let Some(triangle) = changed.pop() {
            for side in 4 * triangle..4 * triangle + 3 {
                let Some((points, at, foot)) = self.around(side) else { continue };
                let [a, b, c, d] = [0, 1, 2, 3];
                if turns == 0 || points[c] == points[d] || !in_circle([at[a], at[b], at[c]], at[d]) {
                    continue;
                }
                let make =
                    |way: [usize; 3]| Triangle::new(way.map(|i| points[i]), way.map(|i| at[i]), way.map(|i| foot[i]));
                let other = self.of(side).0.beyond[side as usize % 4];
                self.swap(side, [make([d, b, c]), make([c, a, d])], None);
                turns -= 1;
                first = first.min(triangle).min(other / 4);
                changed.extend([triangle, other / 4]);
                break;
            }
        }
        first as usize
    }

    fn not_too_many(&self) -> Result<()> {
        if self.triangles.len() > MOST {
            return Err(Error::limit("a face needs more than four million triangles"));
        }
        Ok(())
    }

    fn settle_middle(&mut self, index: usize) -> Result<bool> {
        let t = self.triangles[index];
        let third = 1.0 / 3.0;
        let middle = (t.at[0] + t.at[1] + t.at[2]) * third;
        let (point, normal) = self.sheet.point(middle);
        let long = (0..3).map(|k| (t.foot[(k + 1) % 3] - t.foot[k]).length()).fold(0.0, f64::max);
        if self.sheet.off((t.foot[0] + t.foot[1] + t.foot[2]) * third, middle, point, normal, long) <= DISTANCE {
            // A line on the map can be bent sideways in space. A narrow triangle beside it is then folded over there.
            // Close to a place where the surface itself turns over, smaller triangles would be folded as well
            let across = (t.foot[1] - t.foot[0]).cross(t.foot[2] - t.foot[0]);
            // Nearly all lie the right way round
            if normal.is_none_or(|normal| normal.dot(across) >= 0.0) {
                self.triangles[index].settled = true;
                return Ok(true);
            }
            let k = longest(&t);
            let long = match self.sheet {
                // Its map is stretched without end towards the point that it leaves out, so this one counts in space
                Sheet::Ball { .. } | Sheet::Spindle(_) => {
                    (0..3).map(|k| (t.foot[(k + 1) % 3] - t.foot[k]).length()).fold(0.0, f64::max)
                }
                _ => (t.at[(k + 1) % 3] - t.at[k]).length(),
            };
            let folded = normal.is_some_and(|normal| normal.dot(across) < -FOLDED * long * long);
            let small = (0..3).all(|k| (t.foot[(k + 1) % 3] - t.foot[k]).length() < DISTANCE);
            // Three corners in one line of the map stay in one line however often it is divided, and the same places would
            // come back without end
            let [one, other] = [t.at[1] - t.at[0], t.at[2] - t.at[0]];
            let line = one.cross(other).abs() < IN_LINE * one.dot(one).max(other.dot(other));
            if folded && !small && !line && t.beyond[k] != NONE {
                self.divide(4 * index as u32 + k as u32)?;
            } else {
                self.triangles[index].settled = true;
            }
            return Ok(true);
        }
        // The side that is off most: along a round wall the longest one is straight, and dividing it changes nothing
        let mut off = |k: usize| self.way_of(4 * index as u32 + k as u32).off;
        let inner = (0..3).filter(|k| t.beyond[*k] != NONE).map(|k| (off(k), k)).max_by(|a, b| a.0.total_cmp(&b.0));
        match inner {
            Some((_, k)) => self.split(4 * index as u32 + k as u32),
            None => {
                self.insert((t.at[0] + t.at[1] + t.at[2]) * third, point);
                Ok(true)
            }
        }
    }

    /// Divides the inner sides between these pairs of points.
    pub fn divide_all(&mut self, pairs: &[[u32; 2]]) -> Result<bool> {
        for t in 0..self.triangles.len() {
            for k in 0..3 {
                let [a, b] = [self.triangles[t].points[k], self.triangles[t].points[(k + 1) % 3]];
                if pairs.contains(&[a.min(b), a.max(b)]) && self.triangles[t].beyond[k] != NONE {
                    self.divide(4 * t as u32 + k as u32)?;
                }
            }
        }
        self.refine()
    }

    /// Goes on with a net that was finished on the same map.
    pub fn again(sheet: &'a Sheet<'a>, Finished { triangles, own }: Finished) -> Net<'a> {
        Net { sheet, triangles, own, waiting: Queue::new() }
    }

    pub fn finished(self) -> Finished {
        Finished { triangles: self.triangles, own: self.own }
    }

    pub fn facets(&self) -> Facets {
        // A tip can have many places on the map: what lies between them is a line on the surface or a point
        let is_real = |t: &[u32; 3]| t[0] != t[1] && t[1] != t[2] && t[2] != t[0];
        let triangles = self.triangles.iter().map(|t| t.points).filter(is_real).collect();
        Facets { triangles, own: self.own.clone() }
    }
}
