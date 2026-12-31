// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces of several bodies in one plane, divided by their borders alone.
//!
//! The triangles inside of a flat face are a choice. When the faces of many discs lie in one plane, the long narrow
//! triangles of each cross those of all others at small angles, a thousand times, and what they leave is narrower than
//! the reach. So before the rounds of `net` begin, only the borders of such faces are divided by each other, and each
//! face gets new triangles between them. Where two faces lie on each other these are the same ones, as `flat` says.

use super::flat::fill;
use super::net::{Found, Net, Tag, crossing, sorted};
use super::pool::{Pool, to_segment};
use crate::solid::bounds::{Bounds, Tree};
use geom::Surface;
use num::{Vec2, Vec3, side_of_line};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// Borders that still cross after so many rounds are left to `net`.
const ROUNDS: usize = 10;
/// The sine of the smallest angle at which borders may cross. Within the reach of a line that crosses more slowly lies a
/// long piece of the other one, and the faces above and below would find the crossing at another place of it.
const SLOW: f64 = 0.01;
/// Beyond so many comparisons of points with sides the triangles are quicker.
const MOST: usize = 200_000_000;

/// The triangles of one body in one plane that look to the same side.
struct Face {
    thing: u32,
    normal: Vec3,
    bounds: Bounds,
    /// The sides that only one of the triangles has, each from its first to its second point.
    border: Vec<(u32, u32)>,
}

/// The points along each side of the borders, from the lower number to the higher one, with both ends.
type Chains = BTreeMap<(u32, u32), Vec<u32>>;

fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// A side with the points along it, in its own direction.
fn along(chains: &Chains, (a, b): (u32, u32)) -> Vec<u32> {
    let mut chain = chains.get(&key(a, b)).cloned().unwrap_or_else(|| vec![a.min(b), a.max(b)]);
    if a > b {
        chain.reverse();
    }
    chain
}

/// Puts points into the sides until they meet in points only. `false` when that comes to no end, or when two of them
/// cross too slowly.
fn arranged(pool: &mut Pool, chains: &mut Chains) -> bool {
    for _ in 0..ROUNDS {
        let steps = |chain: &Vec<u32>| chain.windows(2).map(|ends| key(ends[0], ends[1])).collect::<Vec<_>>();
        let pieces: BTreeSet<(u32, u32)> = chains.values().flat_map(steps).filter(|(a, b)| a != b).collect();
        let pieces: Vec<(u32, u32)> = pieces.into_iter().collect();
        let place = |pool: &Pool, (a, b): (u32, u32)| [pool.at(a), pool.at(b)];
        let boxes: Vec<Bounds> = pieces.iter().map(|&ends| Bounds::of(&place(pool, ends)).grown(pool.reach)).collect();
        let tree = Tree::new((0..).zip(boxes.iter().copied()).collect());
        let mut on: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
        let mut near = Vec::new();
        for (i, &one) in pieces.iter().enumerate() {
            near.clear();
            tree.find(&boxes[i], &mut near);
            near.sort_unstable();
            for other in near.iter().filter(|&&j| j as usize > i).map(|&j| pieces[j as usize]) {
                let mut beside = false;
                for (ends, side) in [(one, other), (other, one)] {
                    let [a, b] = place(pool, side);
                    for point in [ends.0, ends.1] {
                        let (far, t) = to_segment(pool.at(point), a, b);
                        if point != side.0 && point != side.1 && far <= pool.reach && t > 0.0 && t < 1.0 {
                            on.entry(side).or_default().push(point);
                            beside = true;
                        }
                    }
                }
                let have_common_end = [other.0, other.1].iter().any(|&end| end == one.0 || end == one.1);
                let ([a, b], [c, d]) = (place(pool, one), place(pool, other));
                if beside || have_common_end {
                    continue;
                }
                if let Some(p) = crossing([a, b, c, d], pool.reach) {
                    let (way, other_way) = (b - a, d - c);
                    if way.cross(other_way).length() < SLOW * way.length() * other_way.length() {
                        return false;
                    }
                    let point = pool.number(p);
                    for side in [one, other].into_iter().filter(|side| side.0 != point && side.1 != point) {
                        on.entry(side).or_default().push(point);
                    }
                }
            }
        }
        if on.is_empty() {
            return true;
        }
        for (side, points) in &mut on {
            let [a, b] = place(pool, *side);
            let at = |point: u32| to_segment(pool.at(point), a, b).1;
            points.sort_by(|&i, &j| at(i).total_cmp(&at(j)).then(i.cmp(&j)));
            points.dedup();
        }
        for chain in chains.values_mut() {
            let mut whole = vec![chain[0]];
            for ends in chain.windows(2) {
                let points = on.get(&key(ends[0], ends[1])).map_or(&[][..], Vec::as_slice);
                if ends[0] < ends[1] {
                    whole.extend(points)
                } else {
                    whole.extend(points.iter().rev())
                }
                whole.push(ends[1]);
            }
            *chain = whole;
        }
    }
    false
}

/// How often a border runs around a place, both seen along an axis.
fn turns(border: &[[Vec2; 2]], p: Vec2) -> i32 {
    let mut count = 0;
    for &[a, b] in border {
        if (a.y <= p.y) != (b.y <= p.y) {
            let up = a.y <= p.y;
            let is_right = side_of_line(a, b, p) == if up { Ordering::Greater } else { Ordering::Less };
            if is_right {
                count += if up { 1 } else { -1 };
            }
        }
    }
    count
}

impl Net {
    /// Divides the faces that lie in one plane by their borders. A plane that is no better for it stays as it is.
    pub fn level(&mut self, surfaces: &[Surface]) -> Result<(), String> {
        let mut planes: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for tag in self.tags.iter().flat_map(|&list| &self.lists[list as usize]) {
            if matches!(surfaces.get(tag.surface as usize), Some(Surface::Plane { .. })) {
                planes.entry(tag.surface).or_default().insert(tag.thing);
            }
        }
        for (surface, _) in planes.into_iter().filter(|(_, things)| things.len() > 1) {
            if let Some(Surface::Plane { frame }) = surfaces.get(surface as usize) {
                self.level_one(surface, frame.z)?;
            }
        }
        Ok(())
    }

    fn level_one(&mut self, surface: u32, up: Vec3) -> Result<(), String> {
        // The faces of each body, those that look along the normal of the plane and those that look against it
        let mut sides: BTreeMap<(u32, bool), BTreeMap<(u32, u32), i32>> = BTreeMap::new();
        let mut faces: BTreeMap<(u32, bool), Face> = BTreeMap::new();
        for (t, &list) in self.tags.iter().enumerate() {
            for tag in self.lists[list as usize].iter().filter(|tag| tag.surface == surface) {
                let [a, b, c] = self.triangles[t];
                let way = if tag.forward { [a, b, c] } else { [a, c, b] };
                let corners = way.map(|corner| self.pool.at(corner));
                let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
                let key = (tag.thing, normal.dot(up) > 0.0);
                let face = faces.entry(key).or_insert_with(|| Face {
                    thing: tag.thing,
                    normal: Vec3::ZERO,
                    bounds: Bounds::NOTHING,
                    border: Vec::new(),
                });
                face.normal = face.normal + normal;
                corners.iter().for_each(|&p| face.bounds.add(p));
                for k in 0..3 {
                    let (from, to) = (way[k], way[(k + 1) % 3]);
                    let count = sides.entry(key).or_default().entry((from.min(to), from.max(to))).or_insert(0);
                    *count += if from < to { 1 } else { -1 };
                }
            }
        }
        for (key, sides) in sides {
            let Some(face) = faces.get_mut(&key) else { continue };
            for ((a, b), count) in sides {
                face.border.extend((0..count.abs()).map(|_| if count > 0 { (a, b) } else { (b, a) }));
            }
        }
        // Faces that are away from those of the other bodies need nothing
        let reach = self.pool.reach;
        let bounds: Vec<(u32, Bounds)> = faces.values().map(|face| (face.thing, face.bounds.grown(reach))).collect();
        faces.retain(|key, face| bounds.iter().any(|(thing, other)| *thing != key.0 && other.meets(&face.bounds)));
        let count: usize = faces.values().map(|face| face.border.len()).sum();
        if faces.len() < 2 || count.saturating_mul(count) > MOST {
            return Ok(());
        }
        let mut chains: Chains = BTreeMap::new();
        for &(a, b) in faces.values().flat_map(|face| &face.border) {
            chains.insert(key(a, b), vec![a.min(b), a.max(b)]);
        }
        if !arranged(&mut self.pool, &mut chains) {
            return Ok(());
        }
        self.fill_level(surface, &faces, &chains)
    }

    /// New triangles for the faces, and for those beside them that share a divided side.
    fn fill_level(&mut self, surface: u32, faces: &BTreeMap<(u32, bool), Face>, chains: &Chains) -> Result<(), String> {
        let mut made = Vec::new();
        let all: BTreeSet<(u32, u32)> =
            chains.values().flat_map(|chain| chain.windows(2).map(|ends| key(ends[0], ends[1]))).collect();
        let points: BTreeSet<u32> = all.iter().flat_map(|&(a, b)| [a, b]).collect();
        for face in faces.values() {
            let border: Vec<(u32, u32)> = face
                .border
                .iter()
                .flat_map(|&side| along(chains, side).windows(2).map(|ends| (ends[0], ends[1])).collect::<Vec<_>>())
                .collect();
            let size = [face.normal.x.abs(), face.normal.y.abs(), face.normal.z.abs()];
            let axis = if size[2] >= size[0] && size[2] >= size[1] { 2 } else { usize::from(size[1] > size[0]) };
            let flat = |p: Vec3| match axis {
                0 => Vec2::new(p.y, p.z),
                1 => Vec2::new(p.z, p.x),
                _ => Vec2::new(p.x, p.y),
            };
            let seen: Vec<[Vec2; 2]> =
                border.iter().map(|&(a, b)| [flat(self.pool.at(a)), flat(self.pool.at(b))]).collect();
            let on_border: BTreeSet<u32> = border.iter().map(|side| side.0).collect();
            let own: BTreeSet<(u32, u32)> = border.iter().map(|&(a, b)| key(a, b)).collect();
            let is_inside = |p: Vec3| turns(&seen, flat(p)) != 0;
            let inner: BTreeSet<u32> = points
                .iter()
                .copied()
                .filter(|&point| !on_border.contains(&point) && is_inside(self.pool.at(point)))
                .collect();
            let has = |point: &u32| on_border.contains(point) || inner.contains(point);
            let ties: Vec<(u32, u32)> = all
                .iter()
                .copied()
                .filter(|side| !own.contains(side) && has(&side.0) && has(&side.1))
                .filter(|side| is_inside((self.pool.at(side.0) + self.pool.at(side.1)) / 2.0))
                .collect();
            let inner: Vec<u32> = inner.into_iter().collect();
            let Ok((triangles, None)) = fill(&mut self.pool, face.normal, &border, &inner, &ties) else {
                return Ok(());
            };
            // Borders that run beside each other nearly within the reach can fold a face. Then the rounds do better
            let size = |t: &[u32; 3]| {
                let [a, b, c] = t.map(|i| self.pool.at(i));
                (b - a).cross(c - a).length()
            };
            let long: f64 = border.iter().map(|&(a, b)| (self.pool.at(b) - self.pool.at(a)).length()).sum();
            if (triangles.iter().map(size).sum::<f64>() - face.normal.length()).abs() > self.pool.reach * long {
                return Ok(());
            }
            for (corners, forward) in triangles.into_iter().map(sorted) {
                let list = self.list(vec![Tag { thing: face.thing, surface, forward }]);
                made.push((corners, list, true));
            }
        }
        let mut found = Found::new(&self.triangles);
        for (i, side) in found.sides.iter().enumerate() {
            if let Some(chain) = chains.get(side) {
                found.on_side[i] = chain[1..chain.len() - 1].to_vec();
            }
        }
        let mut kept = Vec::new();
        for t in 0..self.triangles.len() {
            let [a, b, c] = self.place(t);
            let normal = (b - a).cross(c - a);
            let tags = self.lists[self.tags[t] as usize].clone();
            let is_new = |tag: &Tag| {
                let up = [true, false].into_iter().any(|up| faces.contains_key(&(tag.thing, up)));
                tag.surface == surface && up
            };
            let left: Vec<Tag> = tags.iter().filter(|tag| !is_new(tag)).copied().collect();
            if left.is_empty() {
                continue;
            }
            let list = if left.len() == tags.len() { self.tags[t] } else { self.list(left) };
            if found.of[t].iter().all(|&side| found.on_side[side as usize].is_empty()) {
                kept.push((self.triangles[t], list, self.divided[t]));
                continue;
            }
            let border = found.border(&self.triangles, t);
            let (triangles, _) = fill(&mut self.pool, normal, &border, &[], &[])?;
            let lists = [list, self.turned(list)];
            for (corners, same) in triangles.into_iter().map(sorted) {
                made.push((corners, lists[usize::from(!same)], true));
            }
        }
        self.gather(kept, made);
        self.fresh.iter_mut().for_each(|fresh| *fresh = true);
        Ok(())
    }
}
