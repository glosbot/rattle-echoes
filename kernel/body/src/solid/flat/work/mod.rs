// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Divides triangles along the exact borders and gives each the surface of the skin that counts.

mod finish;
mod touches;
mod zone;

use super::net::Net;
use super::piece::{Mark, Piece};
use super::skins::{Skins, Spot};
use super::{APART, FLAT, SNAP};
use crate::Mesh;
use crate::solid::shape::{Edges, NONE};
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// Steps of the border that are shorter, in mm, say nothing about its direction.
const SHORT: f64 = 1e-4;
/// A border turns by 0.25 at most from an end of a side to the next: the cosine. Twice as much would be a kink.
const STRAIGHT: f64 = 0.97;
/// Each round halves the triangles in which the border is still unclear. After so many the body stays as it was.
const ROUNDS: usize = 40;
/// An exact border needs up to four times as many triangles as there were. With so many times as many, and some more for
/// few large ones, it runs away: then the body stays as it was, too.
const MOST: (usize, usize) = (10, 1000);

#[derive(Clone)]
enum Seen {
    Not,
    Unclear,
    Clear(Box<Spot>),
}

pub struct Work<'a> {
    skins: Skins<'a>,
    whole: &'a Mesh,
    /// What of it can change.
    piece: Piece,
    /// What has become of that.
    mesh: Mesh,
    /// For each point of the mesh.
    seen: Vec<Seen>,
    /// For each triangle, clear where its skin is decided anew: in the zone.
    marks: Vec<Mark>,
    /// Edges on which no border could be found.
    given_up: BTreeSet<[u32; 2]>,
    /// Edges on which no other skin comes through.
    level: BTreeSet<[u32; 2]>,
}

fn sorted([a, b]: [u32; 2]) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

impl Work<'_> {
    /// The mesh with exact borders, or `None` when they cannot be found.
    pub fn done(mut self) -> Option<(Mesh, Vec<bool>)> {
        self.put_touches()?;
        self.put_ends()?;
        let (mut round, most) = (0, MOST.0 * self.zone().count() + MOST.1);
        self.turn_needles();
        while self.divide()? | self.refine()? {
            self.turn_needles();
            round += 1;
            if round > ROUNDS || self.zone().count() > most {
                return None;
            }
        }
        let (piece, whole) = (std::mem::take(&mut self.piece), self.whole);
        let (made, marks) = self.finish(&piece)?;
        Some(piece.put_back(whole, made, &marks))
    }

    /// Lets the long side of a triangle whose third corner lies on it go across to the corner behind it.
    ///
    /// A border that crosses this side would get a point beside that corner, and so on in a narrower triangle each time.
    fn turn_needles(&mut self) {
        let is_needle =
            |t: &usize| self.high(&self.mesh.points, self.mesh.triangles[*t]).is_some_and(|high| high.0 < SNAP);
        let needles: Vec<usize> = self.zone().filter(is_needle).collect();
        if needles.is_empty() {
            return;
        }
        let mut net = Net::new(std::mem::take(&mut self.mesh), std::mem::take(&mut self.marks), &self.piece.rim);
        let mut open = needles;
        while let Some(t) = open.pop() {
            let high = |corners: [u32; 3]| self.high(&net.mesh.points, corners);
            let Some((least, long)) = high(net.mesh.triangles[t]).filter(|high| high.0 < SNAP) else { continue };
            let is_better = |parts: [[u32; 3]; 2]| {
                // An edge from one skin to another would be divided again
                self.share(parts[0][1], parts[0][2])
                    && parts.iter().all(|part| high(*part).is_some_and(|high| high.0 > least))
            };
            let turn = net.turn(t, long).filter(|(behind, parts)| net.is_clear(*behind) && is_better(*parts));
            if let Some(turn) = turn {
                net.apply(t, turn);
                open.extend([t, turn.0]);
            }
        }
        (self.mesh, self.marks) = net.done();
    }

    /// How far a corner of a triangle lies from its longest side, seen from above, and which side that is.
    fn high(&self, points: &[Vec3], corners: [u32; 3]) -> Option<(f64, usize)> {
        let [a, b, c] = corners.map(|corner| points[corner as usize]);
        let sides = [b - a, c - b, a - c];
        let long = (0..3).max_by(|&i, &j| sides[i].length().total_cmp(&sides[j].length()))?;
        let across = sides[0].cross(sides[1]);
        let longest = sides[long].length();
        if across.length() > 0.1 * longest * longest {
            return Some((0.1 * longest, long));
        }
        // From the exact surface: a small bend lifts a corner more than it lies beside the side
        let spot = self.spot(corners[(long + 2) % 3])?;
        let (_, normal) = self.skins.off(*spot.top.first()?, points[corners[(long + 2) % 3] as usize])?;
        Some((across.dot(normal) * normal.dot(spot.way).signum() / longest, long))
    }

    /// Whether a skin counts at both points.
    fn share(&self, a: u32, b: u32) -> bool {
        self.spot(a).zip(self.spot(b)).is_some_and(|(a, b)| !a.top.is_disjoint(&b.top))
    }

    fn spot(&self, point: u32) -> Option<&Spot> {
        if let Seen::Clear(spot) = &self.seen[point as usize] { Some(spot) } else { None }
    }

    /// The triangles whose skin is decided anew.
    fn zone(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.marks.len()).filter(|&t| self.marks[t].clear)
    }

    fn corners(&self, t: usize) -> [Vec3; 3] {
        self.mesh.triangles[t].map(|corner| self.mesh.points[corner as usize])
    }

    /// The surfaces that count at all three corners of a triangle; `None` where that is not clear.
    fn common(&self, t: usize) -> Option<BTreeSet<u32>> {
        let [a, b, c] = self.mesh.triangles[t].map(|corner| self.spot(corner));
        let spots = [a?, b?, c?];
        let is_at = |surface: &u32, spot: &Spot| spot.top.contains(surface) || spot.steep.contains(surface);
        let all = spots.iter().flat_map(|spot| spot.top.iter().copied());
        Some(all.filter(|surface| spots.iter().all(|spot| is_at(surface, spot))).collect())
    }

    /// The surface that counts for a triangle, `None` where that is not clear.
    fn counts(&self, t: usize) -> Option<u32> {
        let common = self.common(t)?;
        if common.len() < 2 {
            return common.first().copied();
        }
        let way = self.spot(self.mesh.triangles[t][0])?.way;
        let middle = self.corners(t).iter().fold(Vec3::ZERO, |sum, p| sum + *p) / 3.0;
        let there = self.skins.spot(middle, way, &[]);
        let top = there.map(|spot| spot.top.intersection(&common).copied().collect::<BTreeSet<u32>>());
        let top = top.filter(|top| !top.is_empty()).unwrap_or(common);
        self.skins.first(&top, middle, way)
    }

    /// The surfaces in which skins end at both points.
    fn common_rims(&self, ends: [u32; 2]) -> Vec<u32> {
        let [Some(a), Some(b)] = ends.map(|end| self.spot(end)) else { return Vec::new() };
        let is_there = |rim: &u32| b.rims.contains(rim) || b.rises.contains(rim);
        a.rims.iter().chain(&a.rises).copied().filter(is_there).collect()
    }

    /// Divides the edges between corners that no skin has in common, where one goes over into the other, those through
    /// which another skin comes, and the triangles in which three skins meet. False when there is nothing left to divide.
    fn divide(&mut self) -> Option<bool> {
        let edges = Edges::new(&self.mesh).ok()?;
        let mut new: BTreeMap<u32, u32> = BTreeMap::new();
        let mut changed = false;
        for (number, edge) in edges.edges.iter().enumerate() {
            let known = sorted(edge.ends);
            let inside = edge.triangles.iter().any(|&t| t != NONE && self.marks[t as usize].clear);
            if !inside || self.given_up.contains(&known) {
                continue;
            }
            let [Some(a), Some(b)] = edge.ends.map(|end| self.spot(end)) else { continue };
            let ends = edge.ends.map(|end| self.mesh.points[end as usize]);
            let rims = self.common_rims(edge.ends);
            // Along an edge that a body had before, one skin can change on each side
            let staying = [a, b].map(|spot| spot.top.difference(&spot.ending).copied().collect::<BTreeSet<u32>>());
            let along = [[&a.ending, &b.ending], [&staying[0], &staying[1]]];
            let is_apart = |[a, b]: &[&BTreeSet<u32>; 2]| !a.is_empty() && !b.is_empty() && a.is_disjoint(b);
            let apart = if rims.is_empty() || a.ending.is_empty() || b.ending.is_empty() {
                Some([&a.top, &b.top]).filter(is_apart)
            } else {
                along.into_iter().find(is_apart)
            };
            // On the side of a step where the upper skin lies, that one counts at the step, too
            let dives = |one: &Spot, two: &Spot| {
                !one.flush
                    && two.ending.is_empty()
                    && one.ending.is_disjoint(&two.top)
                    && !one.ending.is_disjoint(&two.here)
            };
            let apart = apart.or_else(|| match [dives(a, b), dives(b, a)] {
                [true, _] => Some([&a.ending, &b.top]),
                [_, true] => Some([&a.top, &b.ending]),
                _ => None,
            });
            // At an angle that is not flat the border is known already
            let is_known = !a.steep.is_disjoint(&b.top) || !b.steep.is_disjoint(&a.top);
            let Some(tops) = apart.filter(|_| !is_known) else {
                if is_known {
                    continue;
                }
                if self.level.contains(&known) {
                    continue;
                }
                if let Some((place, spot)) = self.skins.dip(ends, [a, b]) {
                    let made = self.add(place, Seen::Clear(Box::new(spot)));
                    new.insert(number as u32, made);
                } else {
                    self.level.insert(known);
                }
                continue;
            };
            let Some((t, place, spot)) = self.skins.crossing(ends, [a.way, b.way], [&a.here, &b.here], tops, &rims)
            else {
                self.given_up.insert(known);
                continue;
            };
            let length = (ends[1] - ends[0]).length();
            let close = [t * length < SNAP, (1.0 - t) * length < SNAP];
            if let Some(k) = close.iter().position(|close| *close) {
                if spot.top.is_disjoint(tops[1 - k]) {
                    self.given_up.insert(known);
                } else if let Seen::Clear(corner) = &mut self.seen[edge.ends[k] as usize] {
                    if spot.top.is_subset(&corner.top) && corner.rims.is_empty() == spot.rims.is_empty() {
                        self.given_up.insert(known);
                        continue;
                    }
                    corner.top.extend(spot.top);
                    if corner.rims.is_empty() {
                        (corner.rims, corner.ending, corner.flush) = (spot.rims, spot.ending, spot.flush);
                        corner.hidden.clear();
                    }
                    changed = true;
                }
                continue;
            }
            let made = self.add(place, Seen::Clear(Box::new(spot)));
            new.insert(number as u32, made);
        }
        let mut inner = BTreeMap::new();
        for t in 0..self.marks.len() {
            if self.marks[t].clear
                && edges.of[t].iter().all(|edge| !new.contains_key(edge))
                && let Some((place, spot)) = self.meeting(t)
            {
                inner.insert(t, self.add(place, Seen::Clear(Box::new(spot))));
            }
        }
        changed |= !new.is_empty() || !inner.is_empty();
        self.apply(&edges, &new, &inner);
        Some(changed)
    }

    fn add(&mut self, point: Vec3, seen: Seen) -> u32 {
        self.mesh.points.push(point);
        self.seen.push(seen);
        self.mesh.points.len() as u32 - 1
    }

    /// Halves the edges of the triangles at which the border does not run as the surfaces say: they are too large for its
    /// bends. False when there are none.
    fn refine(&mut self) -> Option<bool> {
        let edges = Edges::new(&self.mesh).ok()?;
        let mut coarse = BTreeSet::new();
        for edge in edges.edges.iter().filter(|edge| edge.triangles[1] != NONE) {
            let [Some(from), Some(to)] = edge.ends.map(|end| self.spot(end)) else { continue };
            if from.top.len() < 2
                || to.top.len() < 2
                || !edge.triangles.iter().all(|&t| self.marks[t as usize].clear)
                || !self.common_rims(edge.ends).is_empty()
            {
                continue;
            }
            let [Some(a), Some(b)] = edge.triangles.map(|t| self.counts(t as usize)) else { continue };
            let ends = edge.ends.map(|end| self.mesh.points[end as usize]);
            let long = (ends[1] - ends[0]).length();
            let high = edge.triangles.map(|t| self.wide(t as usize) / long);
            if a != b && long > SHORT && !self.is_along(ends, [a, b], from.way, high[0].min(high[1]) / 4.0) {
                coarse.extend(edge.triangles.iter().flat_map(|&t| edges.of[t as usize]));
            }
        }
        let mut new = BTreeMap::new();
        for number in coarse {
            let ends = edges.edges[number as usize].ends;
            let [a, b] = ends.map(|end| self.mesh.points[end as usize]);
            let [Some(from), Some(_)] = ends.map(|end| self.spot(end)) else { continue };
            if (b - a).length() > SHORT {
                let middle = (a + b) * 0.5;
                let spot = self.skins.spot(middle, from.way, &self.common_rims(ends));
                let made = self.add(middle, spot.map_or(Seen::Unclear, |spot| Seen::Clear(Box::new(spot))));
                new.insert(number, made);
            }
        }
        self.apply(&edges, &new, &BTreeMap::new());
        Some(!new.is_empty())
    }

    /// Twice the area of a triangle.
    fn wide(&self, t: usize) -> f64 {
        let corners = self.corners(t);
        (corners[1] - corners[0]).cross(corners[2] - corners[0]).length()
    }

    /// Whether two surfaces cross along an edge between two points on both, not farther beside it than `wide`. Where that
    /// is much of the triangles there, the edge could go from one border over to another.
    fn is_along(&self, ends: [Vec3; 2], [a, b]: [u32; 2], way: Vec3, wide: f64) -> bool {
        let chord = ends[1] - ends[0];
        let along = |p: Vec3| {
            let [a, b] = [self.skins.height(a, p, way)?.1, self.skins.height(b, p, way)?.1];
            let border = a.cross(b);
            // Where they hardly cross, their directions tell nothing
            (border.length() > 0.1 * FLAT)
                .then(|| border.dot(chord).abs() > STRAIGHT * border.length() * chord.length())
        };
        let is_on = |part: f64| {
            let p = ends[0] + chord * part;
            let [Some(a), Some(b)] = [a, b].map(|surface| self.skins.height(surface, p, way)) else { return true };
            let apart = (a.0 - b.0).abs();
            apart <= SNAP || apart <= wide * a.1.cross(b.1).length()
        };
        ends.into_iter().all(|p| along(p) != Some(false)) && [0.25, 0.5, 0.75].into_iter().all(is_on)
    }

    /// Divides the triangles at the edges that have got a point, and those that have got one inside.
    fn apply(&mut self, edges: &Edges, new: &BTreeMap<u32, u32>, inner: &BTreeMap<usize, u32>) {
        let mut made = Mesh { points: std::mem::take(&mut self.mesh.points), ..Mesh::default() };
        let mut marks = Vec::with_capacity(self.marks.len());
        for t in 0..self.mesh.triangles.len() {
            let corners = self.mesh.triangles[t];
            let parts = if let Some(&middle) = inner.get(&t) {
                (0..3).map(|k| [corners[k], corners[(k + 1) % 3], middle]).collect()
            } else {
                self.parts(corners, edges.of[t].map(|edge| new.get(&edge).copied()))
            };
            for part in parts {
                made.triangles.push(part);
                made.surfaces.push(self.mesh.surfaces[t]);
                marks.push(self.marks[t]);
            }
        }
        (self.mesh, self.marks) = (made, marks);
    }

    /// The parts of a triangle some of whose edges have got a point; edge k runs from corner k to the next one.
    fn parts(&self, corners: [u32; 3], mids: [Option<u32>; 3]) -> Vec<[u32; 3]> {
        // Without a second one it is the first edge that has a point, otherwise the third that has none
        let count = mids.iter().flatten().count();
        let first = (0..3).find(|&k| mids[k].is_some() && (count != 2 || mids[(k + 1) % 3].is_some())).unwrap_or(0);
        let [a, b, c] = [0, 1, 2].map(|k| corners[(first + k) % 3]);
        match [0, 1, 2].map(|k| mids[(first + k) % 3]) {
            [Some(x), Some(y), Some(z)] => vec![[a, x, z], [b, y, x], [c, z, y], [x, y, z]],
            [Some(x), Some(y), None] => {
                // Across the rest where a skin goes along
                if self.share(a, y) || !self.share(x, c) {
                    vec![[x, b, y], [a, x, y], [a, y, c]]
                } else {
                    vec![[x, b, y], [a, x, c], [x, y, c]]
                }
            }
            [Some(x), ..] => vec![[a, x, c], [x, b, c]],
            _ => vec![corners],
        }
    }

    /// The place where three skins meet in a triangle whose corners have a skin in common by twos only.
    fn meeting(&self, t: usize) -> Option<(Vec3, Spot)> {
        if !self.common(t)?.is_empty() {
            return None;
        }
        let [Some(a), Some(b), Some(c)] = self.mesh.triangles[t].map(|corner| self.spot(corner)) else { return None };
        if [(a, b), (b, c), (c, a)].iter().any(|(one, two)| one.top.is_disjoint(&two.top)) {
            return None;
        }
        let top: BTreeSet<u32> = [a, b, c].iter().flat_map(|spot| spot.top.iter().copied()).collect();
        let surfaces: Vec<u32> = top.iter().copied().collect();
        let corners = self.corners(t);
        let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
        let reach = (0..3).map(|k| (corners[(k + 1) % 3] - corners[k]).length()).fold(APART, f64::max);
        let place = if surfaces.len() == 3 { self.skins.place(&surfaces, middle, 2.0 * reach) } else { None }?;
        let mut spot = self.skins.spot(place, a.way, &[])?;
        spot.top.extend(top);
        Some((place, spot))
    }
}
