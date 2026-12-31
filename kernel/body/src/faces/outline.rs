// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The borders of a face on its flat map, as loops that enclose one area.
//!
//! On a surface that comes back to itself two borders can run all around it, below and above the face. They become one
//! loop: along the lower one, over a bridge to the upper one, back along it, and over the same bridge one turn earlier.
//! A surface that comes back to itself in both directions may also have holes and no other border. Then the map is cut
//! open beside the holes.

use super::net::OWN;
use super::sheet::Sheet;
use num::{Error, Result, Vec2, Vec3, side_of_line};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// A border as it lies on the map, with the face on its left.
#[derive(Clone, Debug)]
pub(crate) struct Ring {
    pub at: Vec<Vec2>,
    /// The number of the mesh point at each place.
    pub points: Vec<u32>,
    /// From the first place to the same point after one walk along the border; 0 when it does not run around.
    pub turn: Vec2,
}

/// An area on the map.
#[derive(Clone, Debug, Default)]
pub(crate) struct Outline {
    pub at: Vec<Vec2>,
    /// The number of the mesh point at each place. A point at a bridge has two places.
    pub points: Vec<u32>,
    /// Numbers of `at`: the area lies to the left.
    pub loops: Vec<Vec<u32>>,
    /// Pairs of sides of the area, each as its first and last place, that are the same line on the surface.
    pub bridges: Vec<[[u32; 2]; 2]>,
    /// Triangles that are there already, beside those that fill the area.
    pub cells: Vec<[u32; 3]>,
    /// The points that are on no border and yet have places here; their numbers begin at `OWN`.
    pub own: Vec<Vec3>,
}

/// More places than this in a border are thinned out while a bridge is looked for.
const MANY: usize = 300;
/// Only so many of the shortest ways to a hole are tried, and first of all to the other border around the surface. A longer
/// one mostly crosses the same hole.
const TRIED: usize = 1000;

impl Ring {
    fn next(&self, i: usize) -> Vec2 {
        if i + 1 < self.at.len() { self.at[i + 1] } else { self.at[0] + self.turn }
    }

    fn previous(&self, i: usize) -> Vec2 {
        if i > 0 { self.at[i - 1] } else { self.at[self.at.len() - 1] - self.turn }
    }

    pub fn runs_around(&self) -> bool {
        self.turn != Vec2::ZERO
    }

    pub fn area(&self) -> f64 {
        area(&self.at)
    }

    pub fn length(&self) -> f64 {
        (0..self.at.len()).map(|i| (self.next(i) - self.at[i]).length()).sum()
    }

    /// Whether the border runs around a place.
    pub fn holds(&self, p: Vec2) -> bool {
        self.turns_around(p) != 0
    }

    /// How often it does, counter-clockwise.
    pub fn turns_around(&self, p: Vec2) -> i32 {
        turns_around(&self.at, p)
    }

    /// Does the way from place i in this direction lead into the area?
    fn opens(&self, i: usize, to: Vec2) -> bool {
        let (before, here, after) = (self.previous(i), self.at[i], self.next(i));
        let left = |a: Vec2, b: Vec2, c: Vec2| side_of_line(a, b, c) == Ordering::Greater;
        if side_of_line(before, here, after) != Ordering::Less {
            left(before, here, to) && left(here, after, to)
        } else {
            left(before, here, to) || left(here, after, to)
        }
    }
}

fn area(at: &[Vec2]) -> f64 {
    let Some(first) = at.first() else { return 0.0 };
    at.windows(2).map(|p| (p[0] - *first).cross(p[1] - *first)).sum::<f64>() * 0.5
}

/// Puts the borders of a face together.
pub(crate) fn outline(rings: Vec<Ring>, sheet: &Sheet) -> Result<Outline> {
    // After how much the map repeats itself, 0 for never
    let period = sheet.period();
    let (around, others): (Vec<Ring>, Vec<Ring>) = rings.into_iter().partition(Ring::runs_around);
    let mut result = Outline::default();
    match around.len() {
        0 if period == [0.0; 2] => {
            for ring in &others {
                result.add(ring, Vec2::ZERO);
            }
            result.touching();
            Ok(result)
        }
        0 => {
            let (outer, holes): (Vec<Ring>, Vec<Ring>) = others.into_iter().partition(|ring| ring.area() > 0.0);
            if outer.is_empty() {
                result = opened(&holes, sheet)?;
            }
            for ring in &outer {
                result.add(ring, Vec2::ZERO);
            }
            result.with_holes(&holes, period)?;
            Ok(result)
        }
        2 => between(around, others, period),
        count => Err(Error::missing(&format!("a face with {count} borders that run around its surface"), "body")),
    }
}

/// The whole of a surface that comes back to itself in both directions. The map is cut open along a line in each
/// direction that crosses no hole. So its four corners are one point, and each side is the same line as the opposite one.
fn opened(holes: &[Ring], sheet: &Sheet) -> Result<Outline> {
    let period = sheet.period();
    let rooms: Vec<[Vec2; 2]> = holes.iter().map(around_all).collect();
    let free = |low: &dyn Fn(Vec2) -> f64, period: f64| {
        let room = free(rooms.iter().map(|[from, to]| [low(*from), low(*to)]).collect(), period);
        room.ok_or_else(|| Error::missing("a closed surface whose holes leave no straight way around it", "body"))
    };
    let ([left, right], [below, above]) = (free(&|p| p.x, period[0])?, free(&|p| p.y, period[1])?);
    // On a regular line where there is one, like the points inside of the face
    let x = left + (right - left) * sheet.cut(Vec2::new(left, below), Vec2::new(right, below))?;
    let y = below + (above - below) * sheet.cut(Vec2::new(x, below), Vec2::new(x, above))?;
    let place = |i: f64, j: f64| Vec2::new(x + i * period[0], y + j * period[1]);
    Ok(Outline {
        at: vec![place(0.0, 0.0), place(1.0, 0.0), place(1.0, 1.0), place(0.0, 1.0)],
        points: vec![OWN; 4],
        loops: vec![vec![0, 1, 2, 3]],
        bridges: vec![[[0, 1], [2, 3]], [[1, 2], [3, 0]]],
        cells: Vec::new(),
        own: vec![sheet.foot(place(0.0, 0.0))],
    })
}

/// The widest part of a circle with this length that none of the pieces covers.
fn free(pieces: Vec<[f64; 2]>, period: f64) -> Option<[f64; 2]> {
    let copies = |[from, to]: [f64; 2]| {
        let first = from - from.rem_euclid(period);
        [-1.0, 0.0, 1.0].map(|turn| [from - first + turn * period, to - first + turn * period])
    };
    let mut pieces: Vec<[f64; 2]> = pieces.into_iter().flat_map(copies).collect();
    pieces.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut covered = pieces.first()?[1];
    let mut widest = [0.0, 0.0];
    for [from, to] in pieces {
        // In front of 0 a copy may be missing. Every gap comes again behind it.
        if from >= 0.0 && from - covered > widest[1] - widest[0] {
            widest = [covered, from];
        }
        covered = covered.max(to);
    }
    (widest[1] - widest[0] > 1e-6 * period).then_some(widest)
}

pub(super) fn between(mut around: Vec<Ring>, mut holes: Vec<Ring>, period: [f64; 2]) -> Result<Outline> {
    let (Some(upper), Some(mut lower)) = (around.pop(), around.pop()) else {
        return Err(Error::broken("two borders were expected"));
    };
    if (upper.turn + lower.turn).length() > 1e-6 * lower.turn.length() {
        return Err(Error::refused("two borders of a face run around its surface in the same direction"));
    }
    loop {
        let obstacles: Vec<&Ring> = holes.iter().collect();
        if let Some(bridge) = shortest(&lower, &upper, &obstacles, period, true) {
            return joined(&lower, &upper, bridge, &holes, period);
        }
        // Holes are in the way. The nearest one becomes a part of the lower border, on a way there and back
        let nearest = |rough: bool| {
            let ways = holes.iter().enumerate().filter_map(|(k, hole)| {
                let others = holes.iter().enumerate().filter(|(i, _)| *i != k).map(|(_, hole)| hole);
                let others: Vec<&Ring> = others.chain([&upper]).collect();
                shortest(&lower, hole, &others, period, rough).map(|bridge| (k, bridge))
            });
            ways.min_by(|a, b| a.1.length.total_cmp(&b.1.length))
        };
        let Some((k, bridge)) = nearest(true).or_else(|| nearest(false)) else {
            return Err(Error::refused("the borders of a face cross each other"));
        };
        let hole = holes.remove(k);
        lower = tied(&lower, &hole, &bridge);
    }
}

#[derive(Clone, Copy)]
struct Bridge {
    /// The place in the lower border and the one in the other border.
    from: usize,
    to: usize,
    /// What has to be added to the places of the other border.
    shift: Vec2,
    length: f64,
}

/// The shortest straight way from a place of the lower border to one of another border that crosses nothing. A `rough`
/// search leaves places out where there are many.
fn shortest(lower: &Ring, other: &Ring, obstacles: &[&Ring], period: [f64; 2], rough: bool) -> Option<Bridge> {
    let [step, other_step] = [lower, other].map(|r| if rough { r.at.len().div_ceil(MANY).max(1) } else { 1 });
    let copies = |period: f64| if period > 0.0 { -1..=1 } else { 0..=0 };
    let near = |d: f64, period: f64| if period > 0.0 { (d / period).round() * period } else { 0.0 };
    let mut ways: Vec<Bridge> = Vec::new();
    for from in (0..lower.at.len()).step_by(step) {
        for to in (0..other.at.len()).step_by(other_step) {
            let off = lower.at[from] - other.at[to];
            for i in copies(period[0]) {
                for j in copies(period[1]) {
                    let shift = Vec2::new(
                        near(off.x, period[0]) + i as f64 * period[0],
                        near(off.y, period[1]) + j as f64 * period[1],
                    );
                    let length = (off - shift).length();
                    let opens = lower.opens(from, other.at[to] + shift) && other.opens(to, lower.at[from] - shift);
                    if opens && length > 0.0 {
                        ways.push(Bridge { from, to, shift, length });
                    }
                }
            }
        }
    }
    let order = |a: &Bridge, b: &Bridge| a.length.total_cmp(&b.length).then((a.from, a.to).cmp(&(b.from, b.to)));
    let rings: Vec<&Ring> = [lower, other].into_iter().chain(obstacles.iter().copied()).collect();
    let boxes: Vec<[Vec2; 2]> = rings.iter().map(|ring| around_all(ring)).collect();
    let free = |way: &Bridge| {
        let ends = [lower.at[way.from], other.at[way.to] + way.shift];
        rings.iter().zip(&boxes).all(|(ring, room)| is_free(ends, ring, *room, period))
    };
    // Where a face goes the long way around a ring, all short ways between its two borders lead over the gap
    let far = other.runs_around() && obstacles.is_empty();
    let (mut rest, mut count) = (&mut ways[..], TRIED);
    while !rest.is_empty() {
        if rest.len() > count {
            rest.select_nth_unstable_by(count, order);
        }
        let (now, later) = rest.split_at_mut(count.min(rest.len()));
        now.sort_unstable_by(order);
        if let Some(found) = now.iter().position(free) {
            return Some(now[found]);
        }
        if !far {
            return None;
        }
        (rest, count) = (later, 4 * count);
    }
    None
}

fn around_all(ring: &Ring) -> [Vec2; 2] {
    let (mut low, mut high) = (ring.at[0], ring.at[0]);
    for p in ring.at.iter().copied().chain([ring.at[0] + ring.turn]) {
        low = Vec2::new(low.x.min(p.x), low.y.min(p.y));
        high = Vec2::new(high.x.max(p.x), high.y.max(p.y));
    }
    [low, high]
}

/// Whether the way between two places crosses or touches no copy of a border, but for places where it begins or ends.
fn is_free([a, b]: [Vec2; 2], ring: &Ring, [low, high]: [Vec2; 2], period: [f64; 2]) -> bool {
    let (from, to) = (Vec2::new(a.x.min(b.x), a.y.min(b.y)), Vec2::new(a.x.max(b.x), a.y.max(b.y)));
    let copies = |from: f64, to: f64, low: f64, high: f64, period: f64| {
        if period > 0.0 {
            ((from - high) / period - 1e-9).ceil() as i64..=((to - low) / period + 1e-9).floor() as i64
        } else {
            0..=0
        }
    };
    let side = |a: Vec2, b: Vec2, c: Vec2| side_of_line(a, b, c) as i8;
    let near = 1e-9 * (b - a).length();
    let same = |p: Vec2, q: Vec2| (p - q).length() <= near;
    for i in copies(from.x, to.x, low.x, high.x, period[0]) {
        for j in copies(from.y, to.y, low.y, high.y, period[1]) {
            let shift = Vec2::new(i as f64 * period[0], j as f64 * period[1]);
            for k in 0..ring.at.len() {
                let (c, d) = (ring.at[k] + shift, ring.next(k) + shift);
                if c.x.max(d.x) < from.x || c.x.min(d.x) > to.x || c.y.max(d.y) < from.y || c.y.min(d.y) > to.y {
                    continue;
                }
                if same(c, a) || same(c, b) || same(d, a) || same(d, b) {
                    continue;
                }
                if side(a, b, c) * side(a, b, d) <= 0 && side(c, d, a) * side(c, d, b) <= 0 {
                    return false;
                }
            }
        }
    }
    true
}

/// The lower border with a detour: over the bridge, along the hole, and back.
fn tied(lower: &Ring, hole: &Ring, bridge: &Bridge) -> Ring {
    let mut result = Ring { at: Vec::new(), points: Vec::new(), turn: lower.turn };
    for i in 0..lower.at.len() {
        result.at.push(lower.at[i]);
        result.points.push(lower.points[i]);
        if i == bridge.from {
            for k in 0..=hole.at.len() {
                let k = (bridge.to + k) % hole.at.len();
                result.at.push(hole.at[k] + bridge.shift);
                result.points.push(hole.points[k]);
            }
            result.at.push(lower.at[i]);
            result.points.push(lower.points[i]);
        }
    }
    result
}

fn joined(lower: &Ring, upper: &Ring, bridge: Bridge, holes: &[Ring], period: [f64; 2]) -> Result<Outline> {
    let mut result = Outline::default();
    let mut known: Vec<(u32, Vec2, u32)> = Vec::new();
    // A border that goes there and back has to name the same places both times
    let mut put = |point: u32, at: Vec2| {
        let found = known.iter().find(|(p, q, _)| *p == point && *q == at).map(|(_, _, number)| *number);
        found.unwrap_or_else(|| {
            result.at.push(at);
            result.points.push(point);
            known.push((point, at, result.at.len() as u32 - 1));
            result.at.len() as u32 - 1
        })
    };
    let (n, m) = (lower.at.len(), upper.at.len());
    let mut border = Vec::with_capacity(n + m + 2);
    for i in bridge.from..=bridge.from + n {
        let turn = if i >= n { lower.turn } else { Vec2::ZERO };
        border.push(put(lower.points[i % n], lower.at[i % n] + turn));
    }
    for i in bridge.to..=bridge.to + m {
        // The upper border runs back
        let turn = if i >= m { Vec2::ZERO } else { lower.turn };
        border.push(put(upper.points[i % m], upper.at[i % m] + bridge.shift + turn));
    }
    let first = [[border[n], border[n + 1]], [border[n + m + 1], border[0]]];
    result.bridges = result.torn(&border, lower.turn);
    result.bridges.push(first);
    if area(&border.iter().map(|i| result.at[*i as usize]).collect::<Vec<_>>()) <= 0.0 {
        return Err(Error::refused("the borders of a face lie the wrong way round"));
    }
    result.loops.push(border);
    result.with_holes(holes, period)?;
    Ok(result)
}

impl Outline {
    /// The ways to tied holes and back that lie on two copies of the map, because the border begins between them.
    fn torn(&self, border: &[u32], turn: Vec2) -> Vec<[[u32; 2]; 2]> {
        let ends = |side: [u32; 2]| side.map(|i| self.points[i as usize]);
        let sides: Vec<[u32; 2]> = border.windows(2).map(|side| [side[0], side[1]]).collect();
        let mut by_ends: BTreeMap<[u32; 2], [u32; 2]> = BTreeMap::new();
        let mut result = Vec::new();
        for side in sides {
            let [from, to] = ends(side);
            by_ends.insert([from, to], side);
            let Some(&back) = by_ends.get(&[to, from]) else { continue };
            let off = self.at[side[0] as usize] - self.at[back[1] as usize];
            if (off.length() - turn.length()).abs() < 1e-6 * turn.length() {
                result.push([back, side]);
            }
        }
        result
    }

    fn add(&mut self, ring: &Ring, shift: Vec2) {
        let first = self.at.len() as u32;
        self.at.extend(ring.at.iter().map(|p| *p + shift));
        self.points.extend(&ring.points);
        self.loops.push((first..self.at.len() as u32).collect());
    }

    /// Gives a corner in which two borders touch one place instead of two. A triangle between the two would have no area,
    /// and its sides would count twice.
    fn touching(&mut self) {
        let mut known: BTreeMap<u32, (usize, u32)> = BTreeMap::new();
        for (number, border) in self.loops.iter_mut().enumerate() {
            for i in border {
                let (own, first) = *known.entry(self.points[*i as usize]).or_insert((number, *i));
                if own != number && self.at[first as usize] == self.at[*i as usize] {
                    *i = first;
                }
            }
        }
    }

    /// Adds each hole where it lies inside of what is there.
    fn with_holes(&mut self, holes: &[Ring], period: [f64; 2]) -> Result<()> {
        let outer = self.loops.clone();
        let (mut low, mut high) = (self.at[0], self.at[0]);
        for p in &self.at {
            low = Vec2::new(low.x.min(p.x), low.y.min(p.y));
            high = Vec2::new(high.x.max(p.x), high.y.max(p.y));
        }
        for hole in holes {
            let [from, to] = around_all(hole);
            let copies = |low: f64, high: f64, from: f64, to: f64, period: f64| {
                if period > 0.0 {
                    ((low - from) / period - 1e-6).ceil() as i64..=((high - to) / period + 1e-6).floor() as i64
                } else {
                    0..=0
                }
            };
            let mut best: Option<(usize, Vec2)> = None;
            for i in copies(low.x, high.x, from.x, to.x, period[0]) {
                for j in copies(low.y, high.y, from.y, to.y, period[1]) {
                    let shift = Vec2::new(i as f64 * period[0], j as f64 * period[1]);
                    let step = hole.at.len().div_ceil(12);
                    let inside = hole.at.iter().step_by(step).filter(|p| self.holds(&outer, **p + shift)).count();
                    if best.is_none_or(|(most, _)| inside > most) {
                        best = Some((inside, shift));
                    }
                }
            }
            let Some((_, shift)) = best.filter(|(inside, _)| *inside > 0) else {
                return Err(Error::refused("a hole of a face lies outside of its border"));
            };
            self.add(hole, shift);
        }
        Ok(())
    }

    /// Whether the loops run around a place.
    fn holds(&self, loops: &[Vec<u32>], p: Vec2) -> bool {
        let border = |border: &Vec<u32>| border.iter().map(|i| self.at[*i as usize]).collect::<Vec<_>>();
        loops.iter().map(|l| turns_around(&border(l), p)).sum::<i32>() != 0
    }
}

/// How often a closed border runs around a place, counter-clockwise.
fn turns_around(border: &[Vec2], p: Vec2) -> i32 {
    let mut turns = 0;
    for (k, &a) in border.iter().enumerate() {
        let b = border[(k + 1) % border.len()];
        if (a.y <= p.y) != (b.y <= p.y) {
            let left = side_of_line(a, b, p);
            if a.y <= p.y && left == Ordering::Greater {
                turns += 1;
            } else if b.y <= p.y && left == Ordering::Less {
                turns -= 1;
            }
        }
    }
    turns
}
