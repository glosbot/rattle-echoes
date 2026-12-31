// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles of many bodies that meet only in common corners and sides.
//!
//! At first every body has its own triangles. Then, round after round, a triangle that is touched or crossed by another
//! one gets the points and lines in which that happens, and is divided along them; a side is divided in all of its
//! triangles at once. It ends when nothing touches or crosses any more except in common corners and sides.
//!
//! Points within the reach of each other are one from the start, and a new point is never made within the reach of an old
//! one. Points never move. Joining points and dividing sides changes no border of a body, so what was closed stays
//! closed, whatever the rounding does.

use super::flat::fill;
use super::pool::{Pool, to_segment};
use crate::Mesh;
use crate::solid::bounds::{Bounds, Tree};
use geom::Surface;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// After so many rounds it is given up. Two or three are usual; each point where three faces cross can cost one more.
const ROUNDS: usize = 25;
/// Each round has fewer new triangles than the one before, until there are none. When there are this many times as many
/// as there have been already, and `SOME` more, the faces cut each other into ever smaller pieces and come to no end.
const TIMES: usize = 4;
const SOME: usize = 500;
/// The same holds when a later round finds so many points for each triangle: most have none by then.
const MANY: usize = 8;
/// Why faces come to no end.
pub(super) const NEARLY: &str =
    "dividing bodies whose faces lie beside each other so nearly that they cross over and over";
/// After so many rounds what counts as near is halved with each further one. Where two faces nearly touch along a strip,
/// every new point lies just beside other triangles, makes new ones there, and that would go on without an end.
const CALM: i32 = 3;

/// What a triangle belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tag {
    /// The number of the body.
    pub thing: u32,
    /// The surface it lies on there.
    pub surface: u32,
    /// The triangle, with its corners in rising order, looks the way it does in the body.
    pub forward: bool,
}

pub struct Net {
    pub pool: Pool,
    /// Their corners in rising order. No two have the same ones.
    pub triangles: Vec<[u32; 3]>,
    /// For each triangle the bodies that it belongs to, as a number in `lists`.
    pub tags: Vec<u32>,
    pub lists: Vec<Vec<Tag>>,
    known: BTreeMap<Vec<Tag>, u32>,
    /// Made or changed in the last round.
    pub(super) fresh: Vec<bool>,
    /// Made by some round. Triangles of one body that are as they came do not cross each other.
    pub(super) divided: Vec<bool>,
    solid: Vec<bool>,
    /// Up to this distance a point of one triangle is on another in this round, in millimetres.
    eye: f64,
}

/// The three corners in rising order, and whether that looks the same way.
pub(super) fn sorted(t: [u32; 3]) -> ([u32; 3], bool) {
    let mut corners = t;
    corners.sort_unstable();
    let same = [t, [t[1], t[2], t[0]], [t[2], t[0], t[1]]].contains(&corners);
    (corners, same)
}

/// A triangle with its plane.
struct Shape {
    corners: [Vec3; 3],
    /// `None` for one that is thinner than the reach: it has sides only.
    normal: Option<Vec3>,
    bounds: Bounds,
}

impl Shape {
    fn new(corners: [Vec3; 3], reach: f64) -> Shape {
        let [a, b, c] = corners;
        let across = (b - a).cross(c - a);
        let longest = (b - a).length().max((c - b).length()).max((a - c).length());
        let normal = if across.length() > reach * longest { across.unit() } else { None };
        Shape { corners, normal, bounds: Bounds::of(&corners) }
    }

    fn heights(&self, points: &[Vec3; 3]) -> Option<[f64; 3]> {
        self.normal.map(|n| points.map(|p| n.dot(p - self.corners[0])))
    }

    /// Is the point above or below the inside of the triangle?
    fn covers(&self, p: Vec3) -> bool {
        self.normal.is_some_and(|n| {
            (0..3).all(|k| (self.corners[(k + 1) % 3] - self.corners[k]).cross(p - self.corners[k]).dot(n) > 0.0)
        })
    }

    /// The nearest side of the triangle: its number and the distance.
    fn nearest_side(&self, p: Vec3) -> (usize, f64) {
        let far = [0, 1, 2].map(|k| to_segment(p, self.corners[k], self.corners[(k + 1) % 3]).0);
        let k = if far[0] <= far[1] && far[0] <= far[2] { 0 } else { 1 + usize::from(far[2] < far[1]) };
        (k, far[k])
    }
}

/// The new points of a round.
pub(super) struct Found {
    /// The ends of all sides, sorted.
    pub sides: Vec<(u32, u32)>,
    /// The sides of each triangle: from its first corner to its second, and so on.
    pub of: Vec<[u32; 3]>,
    pub on_side: Vec<Vec<u32>>,
    inside: Vec<Vec<u32>>,
}

impl Net {
    pub fn new(meshes: &[(&Mesh, bool)], reach: f64) -> Net {
        let mut bounds = Bounds::NOTHING;
        for p in meshes.iter().flat_map(|(mesh, _)| &mesh.points) {
            bounds.add(*p);
        }
        let middle = if meshes.iter().all(|(mesh, _)| mesh.points.is_empty()) {
            Vec3::ZERO
        } else {
            (bounds.low + bounds.high) / 2.0
        };
        let mut net = Net {
            pool: Pool::new(reach, middle),
            triangles: Vec::new(),
            tags: Vec::new(),
            lists: Vec::new(),
            known: BTreeMap::new(),
            fresh: Vec::new(),
            divided: Vec::new(),
            solid: meshes.iter().map(|(_, solid)| *solid).collect(),
            eye: reach,
        };
        let mut made = Vec::new();
        for (thing, (mesh, _)) in meshes.iter().enumerate() {
            let own: Vec<u32> = mesh.points.iter().map(|&p| net.pool.number(p)).collect();
            for (t, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
                let (corners, forward) = sorted(t.map(|i| own[i as usize]));
                let list = net.list(vec![Tag { thing: thing as u32, surface, forward }]);
                made.push((corners, list, false));
            }
        }
        net.gather(Vec::new(), made);
        net
    }

    /// The number of a list of tags. A solid that is there from both sides has a wall without thickness, which is none.
    pub(super) fn list(&mut self, mut tags: Vec<Tag>) -> u32 {
        tags.sort_unstable();
        let mut kept: Vec<Tag> = Vec::with_capacity(tags.len());
        for tag in tags {
            let turned = |other: &Tag| other.thing == tag.thing && other.forward != tag.forward;
            if self.solid[tag.thing as usize]
                && let Some(at) = kept.iter().position(turned)
            {
                kept.remove(at);
            } else if self.solid[tag.thing as usize] || !kept.iter().any(|other| other.thing == tag.thing) {
                kept.push(tag);
            }
        }
        if let Some(&number) = self.known.get(&kept) {
            return number;
        }
        self.lists.push(kept.clone());
        self.known.insert(kept, self.lists.len() as u32 - 1);
        self.lists.len() as u32 - 1
    }

    pub(super) fn turned(&mut self, list: u32) -> u32 {
        let tags = self.lists[list as usize].iter().map(|tag| Tag { forward: !tag.forward, ..*tag }).collect();
        self.list(tags)
    }

    /// Takes over what has stayed and what was made, and makes one triangle of those with the same corners.
    pub(super) fn gather(&mut self, kept: Vec<([u32; 3], u32, bool)>, made: Vec<([u32; 3], u32, bool)>) {
        let first_made = kept.len();
        let all: Vec<_> = kept.into_iter().chain(made).collect();
        let mut order: Vec<u32> = (0..all.len() as u32).collect();
        order.retain(|&i| {
            let t = all[i as usize].0;
            t[0] != t[1] && t[1] != t[2]
        });
        order.sort_by_key(|&i| (all[i as usize].0, i));
        let mut groups: Vec<(u32, u32, u32)> = Vec::new();
        for same in order.chunk_by(|&a, &b| all[a as usize].0 == all[b as usize].0) {
            let list = if let [one] = same {
                all[*one as usize].1
            } else {
                let tags = same.iter().flat_map(|&i| self.lists[all[i as usize].1 as usize].clone()).collect();
                self.list(tags)
            };
            if !self.lists[list as usize].is_empty() {
                groups.push((same[0], same[same.len() - 1], list));
            }
        }
        // In the order in which they came, so that neighbours stay near each other
        groups.sort_unstable();
        self.triangles = groups.iter().map(|&(i, _, _)| all[i as usize].0).collect();
        self.tags = groups.iter().map(|&(_, _, list)| list).collect();
        self.fresh = groups.iter().map(|&(_, last, _)| last as usize >= first_made).collect();
        self.divided = groups.iter().map(|&(i, last, _)| all[i as usize].2 || all[last as usize].2).collect();
    }

    pub fn place(&self, t: usize) -> [Vec3; 3] {
        self.triangles[t].map(|i| self.pool.at(i))
    }

    /// The solids whose skin a triangle belongs to.
    pub fn solids(&self, t: usize) -> impl Iterator<Item = &Tag> {
        self.lists[self.tags[t] as usize].iter().filter(|tag| self.solid[tag.thing as usize])
    }

    /// Divides the triangles until they meet in common corners and sides only.
    pub fn settle(&mut self, surfaces: &[Surface]) -> Result<(), String> {
        // All new points lie within the reach of triangles of two bodies. So what is away from the other bodies stays as
        // it is, and the rounds need not look at it.
        let near = self.near_others();
        let mut away = Vec::new();
        let mut rest = Vec::new();
        for (t, near) in near.into_iter().enumerate() {
            let own = (self.triangles[t], self.tags[t], self.divided[t]);
            if near { rest.push(own) } else { away.push(own) }
        }
        if rest.is_empty() {
            return Ok(());
        }
        self.gather(Vec::new(), rest);
        self.level(surfaces)?;
        let mut fewest = usize::MAX;
        for round in 0..ROUNDS {
            // The first rounds bring the bodies together, all of them and then what is new in all of them
            if round > 1 {
                let fresh = self.fresh.iter().filter(|fresh| **fresh).count();
                fewest = fewest.min(fresh);
                if fresh > TIMES * fewest + SOME {
                    return Err(NEARLY.to_string());
                }
            }
            self.eye = self.pool.reach * 0.5f64.powi((round as i32 - CALM).max(0));
            if !self.round(round > 1)? {
                let done = (0..self.triangles.len()).map(|t| (self.triangles[t], self.tags[t], self.divided[t]));
                let done = done.collect();
                self.gather(away, done);
                return Ok(());
            }
        }
        Err(NEARLY.to_string())
    }

    /// For each triangle whether its box comes near one of another body.
    fn near_others(&self) -> Vec<bool> {
        // Each round can put a point one reach and a half beside a triangle
        let margin = 2.0 * ROUNDS as f64 * self.pool.reach;
        let mut boxes: Vec<Vec<(u32, Bounds)>> = vec![Vec::new(); self.solid.len()];
        for (t, &list) in self.tags.iter().enumerate() {
            let own = Bounds::of(&self.place(t)).grown(margin);
            for tag in &self.lists[list as usize] {
                boxes[tag.thing as usize].push((t as u32, own));
            }
        }
        let around = |own: &Vec<(u32, Bounds)>| {
            own.iter().fold(Bounds::NOTHING, |mut all, (_, one)| {
                all.add(one.low);
                all.add(one.high);
                all
            })
        };
        let around: Vec<Bounds> = boxes.iter().map(around).collect();
        let mut near = vec![false; self.triangles.len()];
        for (i, own) in boxes.iter().enumerate() {
            for (j, other) in boxes.iter().enumerate().filter(|(j, _)| *j != i && around[i].meets(&around[*j])) {
                let close: Vec<_> = other.iter().filter(|(_, one)| one.meets(&around[i])).copied().collect();
                let tree = Tree::new(close);
                for (t, one) in own.iter().filter(|(_, one)| one.meets(&around[j])) {
                    near[*t as usize] = near[*t as usize] || tree.has(one);
                }
            }
        }
        near
    }

    fn round(&mut self, is_late: bool) -> Result<bool, String> {
        let reach = self.pool.reach;
        let shapes: Vec<Shape> = (0..self.triangles.len()).map(|t| Shape::new(self.place(t), reach)).collect();
        let boxes = shapes.iter().enumerate().map(|(i, shape)| (i as u32, shape.bounds.grown(reach))).collect();
        let tree = Tree::new(boxes);
        let mut found = Found::new(&self.triangles);
        let mut pairs: Vec<[u32; 2]> = Vec::new();
        let mut near = Vec::new();
        let fresh = self.fresh.clone();
        for i in (0..self.triangles.len()).filter(|&i| fresh[i]) {
            near.clear();
            tree.find(&shapes[i].bounds.grown(reach), &mut near);
            near.sort_unstable();
            for &j in &near {
                let other = j as usize;
                if other == i || fresh[other] && other < i || self.are_one_body(i, other) {
                    continue;
                }
                if self.meet([i, other], [&shapes[i], &shapes[other]], &mut found) {
                    pairs.push([i as u32, j]);
                }
            }
        }
        for (side, on) in found.on_side.iter_mut().enumerate().filter(|(_, on)| !on.is_empty()) {
            let [a, b] = [found.sides[side].0, found.sides[side].1].map(|i| self.pool.at(i));
            on.sort_unstable();
            on.dedup();
            on.sort_by(|&i, &j| to_segment(self.pool.at(i), a, b).1.total_cmp(&to_segment(self.pool.at(j), a, b).1));
        }
        let points = found.on_side.iter().chain(&found.inside).map(Vec::len).sum::<usize>();
        if is_late && points > MANY * self.triangles.len() + SOME {
            return Err(NEARLY.to_string());
        }
        let ties = self.ties(&pairs, &shapes, &found);
        self.divide(&found, &ties)
    }

    /// Triangles that came together in one body and are still whole.
    fn are_one_body(&self, i: usize, j: usize) -> bool {
        if self.divided[i] || self.divided[j] {
            return false;
        }
        let one = &self.lists[self.tags[i] as usize];
        self.lists[self.tags[j] as usize].iter().any(|tag| one.iter().any(|other| other.thing == tag.thing))
    }

    /// Finds the points in which two triangles touch or cross. `false` if they are away from each other.
    fn meet(&mut self, pair: [usize; 2], shapes: [&Shape; 2], found: &mut Found) -> bool {
        let reach = self.eye;
        let own = pair.map(|t| self.triangles[t]);
        let heights = [0, 1].map(|i| shapes[1 - i].heights(&shapes[i].corners));
        for heights in heights.iter().flatten() {
            if heights.iter().all(|h| *h > reach) || heights.iter().all(|h| *h < -reach) {
                return false;
            }
        }
        // Corners of one that lie on the other
        let mut lies_on = [[false; 3]; 2];
        for i in 0..2 {
            for k in 0..3 {
                let (point, p) = (own[i][k], shapes[i].corners[k]);
                if own[1 - i].contains(&point) {
                    lies_on[i][k] = true;
                    continue;
                }
                let (side, far) = shapes[1 - i].nearest_side(p);
                if far <= reach {
                    found.on_side[found.of[pair[1 - i]][side] as usize].push(point);
                    lies_on[i][k] = true;
                } else if heights[i].is_some_and(|h| h[k].abs() <= reach) && shapes[1 - i].covers(p) {
                    found.inside[pair[1 - i]].push(point);
                    lies_on[i][k] = true;
                }
            }
        }
        // Sides that cross sides
        for k in 0..3 {
            for l in 0..3 {
                let (a, b) = (own[0][k], own[0][(k + 1) % 3]);
                let (c, d) = (own[1][l], own[1][(l + 1) % 3]);
                if a == c || a == d || b == c || b == d {
                    continue;
                }
                let ends = [a, b, c, d].map(|i| self.pool.at(i));
                if let Some(p) = crossing(ends, reach) {
                    let point = self.pool.number(p);
                    if point != a && point != b {
                        found.on_side[found.of[pair[0]][k] as usize].push(point);
                    }
                    if point != c && point != d {
                        found.on_side[found.of[pair[1]][l] as usize].push(point);
                    }
                }
            }
        }
        // Sides that go through the inside
        for i in 0..2 {
            let Some(h) = heights[i] else { continue };
            for k in 0..3 {
                let n = (k + 1) % 3;
                if lies_on[i][k] || lies_on[i][n] || !(h[k] > 0.0 && h[n] < 0.0 || h[k] < 0.0 && h[n] > 0.0) {
                    continue;
                }
                let (a, b) = (shapes[i].corners[k], shapes[i].corners[n]);
                // From the same end for both triangles of a side
                let p = if own[i][k] < own[i][n] {
                    a + (b - a) * (h[k] / (h[k] - h[n]))
                } else {
                    b + (a - b) * (h[n] / (h[n] - h[k]))
                };
                if !shapes[1 - i].covers(p) || shapes[1 - i].nearest_side(p).1 <= reach {
                    continue;
                }
                let point = self.pool.number(p);
                if point != own[i][k] && point != own[i][n] {
                    found.on_side[found.of[pair[i]][k] as usize].push(point);
                }
                if !own[1 - i].contains(&point) {
                    found.inside[pair[1 - i]].push(point);
                }
            }
        }
        true
    }

    /// The lines that each triangle has to contain, between points that it shares with others.
    fn ties(&self, pairs: &[[u32; 2]], shapes: &[Shape], found: &Found) -> Vec<Vec<(u32, u32)>> {
        let mut ties: Vec<Vec<(u32, u32)>> = vec![Vec::new(); self.triangles.len()];
        // A large triangle can be in thousands of pairs and have thousands of points
        let mut known: Vec<Option<Rc<BTreeSet<u32>>>> = vec![None; self.triangles.len()];
        for &pair in pairs {
            let pair = pair.map(|t| t as usize);
            let points = pair.map(|t| {
                let new = || Rc::new(found.points_of(&self.triangles, t));
                known[t].get_or_insert_with(new).clone()
            });
            let (few, many) =
                if points[0].len() < points[1].len() { (&points[0], &points[1]) } else { (&points[1], &points[0]) };
            let mut common: Vec<u32> = few.iter().copied().filter(|i| many.contains(i)).collect();
            if common.len() < 2 {
                continue;
            }
            let at = |i: u32| self.pool.at(i);
            // The two that are farthest apart
            let far_from = |p: Vec3| {
                let far = |&i: &u32| (at(i) - p).length();
                common.iter().copied().max_by(|i, j| far(i).total_cmp(&far(j)).then(j.cmp(i))).unwrap_or(common[0])
            };
            let from = far_from(at(common[0]));
            let to = far_from(at(from));
            let (a, b) = (at(from), at(to));
            let in_line = common.iter().all(|&i| to_segment(at(i), a, b).0 <= 4.0 * self.pool.reach);
            if in_line {
                common.sort_by(|&i, &j| to_segment(at(i), a, b).1.total_cmp(&to_segment(at(j), a, b).1));
                for ends in common.windows(2) {
                    for t in pair {
                        ties[t].push((ends[0], ends[1]));
                    }
                }
                continue;
            }
            // They lie on each other: each one gets the border of the other
            for i in 0..2 {
                for k in 0..3 {
                    let chain = found.chain(&self.triangles, pair[i], k);
                    for ends in chain.windows(2) {
                        if points[1 - i].contains(&ends[0]) && points[1 - i].contains(&ends[1]) {
                            ties[pair[1 - i]].push((ends[0], ends[1]));
                        }
                    }
                }
            }
        }
        for (t, ties) in ties.iter_mut().enumerate().filter(|(_, ties)| !ties.is_empty()) {
            for tie in ties.iter_mut() {
                *tie = (tie.0.min(tie.1), tie.0.max(tie.1));
            }
            ties.sort_unstable();
            ties.dedup();
            // What runs along the border is there already
            let mut border = BTreeSet::new();
            for k in 0..3 {
                for ends in found.chain(&self.triangles, t, k).windows(2) {
                    border.insert((ends[0].min(ends[1]), ends[0].max(ends[1])));
                }
            }
            ties.retain(|tie| !border.contains(tie));
        }
        debug_assert_eq!(shapes.len(), ties.len());
        ties
    }

    fn divide(&mut self, found: &Found, ties: &[Vec<(u32, u32)>]) -> Result<bool, String> {
        let (mut kept, mut made) = (Vec::new(), Vec::new());
        let mut left = None;
        let is_touched = |t: usize| {
            let whole = found.of[t].iter().all(|&side| found.on_side[side as usize].is_empty());
            !(whole && found.inside[t].is_empty() && ties[t].is_empty())
        };
        for t in 0..self.triangles.len() {
            if !is_touched(t) {
                kept.push((self.triangles[t], self.tags[t], self.divided[t]));
                continue;
            }
            let border = found.border(&self.triangles, t);
            let on_border: BTreeSet<u32> = border.iter().map(|side| side.0).collect();
            let mut inner = found.inside[t].clone();
            inner.sort_unstable();
            inner.dedup();
            inner.retain(|point| !on_border.contains(point));
            let [a, b, c] = self.place(t);
            let normal = (b - a).cross(c - a);
            let (triangles, why) = fill(&mut self.pool, normal, &border, &inner, &ties[t])?;
            left = left.or(why);
            let lists = [self.tags[t], self.turned(self.tags[t])];
            for (corners, same) in triangles.into_iter().map(sorted) {
                made.push((corners, lists[usize::from(!same)], true));
            }
        }
        // Beside a triangle thinner than the reach both ways to divide can pass too close to a corner of it. Then the
        // same triangles come out again. They meet in common sides, so that is no fault, and nothing better comes.
        let touched = kept.len() != self.triangles.len();
        let sorted = |net: &Net| {
            let mut all: Vec<([u32; 3], u32)> = net.triangles.iter().copied().zip(net.tags.iter().copied()).collect();
            all.sort_unstable();
            all
        };
        let old = touched.then(|| sorted(self));
        self.gather(kept, made);
        if old.is_some_and(|old| old.len() != self.triangles.len() || old != sorted(self)) {
            return Ok(true);
        }
        // A line that is still missing at the end is a gap between two rooms. `Cells` sees it in the skin of a solid; two
        // surface bodies would hang together there and nobody would know
        match left {
            Some(why) if self.solid.iter().filter(|solid| !**solid).count() > 1 => Err(why),
            _ => Ok(false),
        }
    }
}

impl Found {
    pub fn new(triangles: &[[u32; 3]]) -> Found {
        let ends = |t: &[u32; 3], k: usize| (t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]));
        let mut sides: Vec<(u32, u32)> = triangles.iter().flat_map(|t| [0, 1, 2].map(|k| ends(t, k))).collect();
        sides.sort_unstable();
        sides.dedup();
        let number = |side| sides.binary_search(&side).unwrap_or(0) as u32;
        let of = triangles.iter().map(|t| [0, 1, 2].map(|k| number(ends(t, k)))).collect();
        Found { on_side: vec![Vec::new(); sides.len()], inside: vec![Vec::new(); triangles.len()], sides, of }
    }

    /// The points along a side of a triangle, both ends too.
    fn chain(&self, triangles: &[[u32; 3]], t: usize, k: usize) -> Vec<u32> {
        let (from, to) = (triangles[t][k], triangles[t][(k + 1) % 3]);
        let on = &self.on_side[self.of[t][k] as usize];
        let mut chain = vec![from];
        if from < to {
            chain.extend(on)
        } else {
            chain.extend(on.iter().rev())
        }
        chain.push(to);
        chain
    }

    /// The border of a triangle, from each point to the next.
    pub fn border(&self, triangles: &[[u32; 3]], t: usize) -> Vec<(u32, u32)> {
        let sides = (0..3).map(|k| self.chain(triangles, t, k));
        sides.flat_map(|chain| chain.windows(2).map(|ends| (ends[0], ends[1])).collect::<Vec<_>>()).collect()
    }

    /// All points of a triangle: its corners, those on its sides and those inside.
    fn points_of(&self, triangles: &[[u32; 3]], t: usize) -> BTreeSet<u32> {
        let on = self.of[t].iter().flat_map(|&side| &self.on_side[side as usize]);
        triangles[t].iter().chain(on).chain(&self.inside[t]).copied().collect()
    }
}

/// Where the insides of two sides a b and c d come within the reach of each other.
pub(super) fn crossing([a, b, c, d]: [Vec3; 4], reach: f64) -> Option<Vec3> {
    let (u, v, w) = (b - a, d - c, c - a);
    let across = u.cross(v);
    let square = across.dot(across);
    if square <= 0.0 {
        return None;
    }
    let (s, t) = (w.cross(v).dot(across) / square, w.cross(u).dot(across) / square);
    if !(s > 0.0 && s < 1.0 && t > 0.0 && t < 1.0) {
        return None;
    }
    let (p, q) = (a + u * s, c + v * t);
    ((p - q).length() <= reach).then_some((p + q) / 2.0)
}
