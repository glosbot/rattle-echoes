// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The skin that all triangles make when each moves outwards by itself, with strips along the edges and parts of balls at
//! the corners. Closed when the mesh is, but it may cross itself.

use super::{Corners, lift};
use crate::reduce::ground::{beside, long, normal};
use crate::reduce::net::key;
use crate::unclean::{solid_angle, touches};
use body::Mesh;
use num::{Error, Result, Vec3};
use std::collections::{HashMap, HashSet};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, SQRT_2, TAU};

/// A sharp corner farther away than this many times the distance is refused: a needle has no end.
const FARTHEST: f64 = 12.0;
/// More points than this are no mesh to work with.
const MOST: usize = 5_000_000;

pub struct Raw<'a> {
    pub mesh: &'a Mesh,
    pub ups: Vec<Vec3>,
    pub distance: f64,
    within: f64,
    corners: Corners,
    /// The largest angle of one step around a round edge.
    pub turn: f64,
    /// The corners at which sides go around inner edges as well, and do not end where they meet.
    whole: Vec<bool>,
    pub made: Mesh,
}

/// The place of a corner of a triangle in the new skin.
type Places = Vec<[u32; 3]>;

/// Where sides go around an inner edge in a raw skin as they do around an outer one, and do not end where they meet.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rounds {
    /// At the corners of triangles that would fold over.
    Needed,
    /// At all corners.
    All,
}

/// The skin `distance` before the mesh, and whether it crosses itself nowhere. The first points are those of the mesh. An
/// open mesh gets a rim from its border to that of the new skin.
pub fn raw(mesh: &Mesh, distance: f64, corners: Corners, within: f64, rounds: Rounds) -> Result<(Mesh, bool)> {
    let mut work = start(mesh, distance, corners, within)?;
    let (mut made, mut places) = work.build()?;
    let is_turned = |made: &Mesh, (t, own): (&[u32; 3], &[u32; 3])| {
        let [old, new] = [(mesh, t), (made, own)].map(|(mesh, t)| normal(t.map(|p| mesh.points[p as usize])));
        old.dot(new) <= 0.0
    };
    if !mesh.triangles.iter().zip(&places).any(|both| is_turned(&made, both)) && touches(&made)?.is_empty() {
        return Ok((made, true));
    }
    if corners == Corners::Sharp {
        return Ok((made, false));
    }
    // Where triangles fold over, a side that ends at an inner edge leaves a gap: only whole rounds count right
    if rounds == Rounds::All {
        work.whole.fill(true);
        return Ok((work.build()?.0, false));
    }
    // Every time but the last adds a corner, so this comes to an end
    loop {
        let mut more = false;
        for (t, _) in mesh.triangles.iter().zip(&places).filter(|both| is_turned(&made, *both)) {
            t.iter().for_each(|&p| more |= !std::mem::replace(&mut work.whole[p as usize], true));
        }
        if !more {
            return Ok((made, false));
        }
        (made, places) = work.build()?;
    }
}

/// The same for sharp corners where the skin crosses itself, as two meshes whose union it is: a skin that stays nearer than
/// the distance at outer edges, and for each such edge and corner the piece up to where the sides meet.
pub fn in_pieces(mesh: &Mesh, distance: f64, within: f64) -> Result<[Mesh; 2]> {
    let mut coarse = start(mesh, distance, Corners::Round, within)?;
    coarse.turn = PI;
    coarse.whole.fill(true);
    let (made, places) = coarse.build()?;
    let mut sharp = start(mesh, distance, Corners::Sharp, within)?;
    sharp.made = Mesh { points: made.points.clone(), ..Mesh::default() };
    Ok([made, sharp.edges(&places)?])
}

pub fn start(mesh: &Mesh, distance: f64, corners: Corners, within: f64) -> Result<Raw<'_>> {
    let mut ups = Vec::with_capacity(mesh.triangles.len());
    for t in &mesh.triangles {
        let place = t.map(|p| mesh.points[p as usize]);
        ups.push(normal(place).unit().ok_or_else(|| {
            let p = place[0];
            Error::refused(format!("a triangle at ({}, {}, {}) has no area; repair the mesh first", p.x, p.y, p.z))
        })?);
    }
    // A square of two triangles on a ball lies twice as deep in its middle as at its sides
    let turn = (2.0 * (1.0 - within / distance).acos() / SQRT_2).min(FRAC_PI_4);
    let made = Mesh { points: mesh.points.clone(), ..Mesh::default() };
    Ok(Raw { mesh, ups, distance, within, corners, turn, whole: vec![false; mesh.points.len()], made })
}

impl Raw<'_> {
    fn build(&mut self) -> Result<(Mesh, Places)> {
        let beside = beside(&self.mesh.triangles);
        let mut places: Places = vec![[u32::MAX; 3]; self.mesh.triangles.len()];
        // The points of the round between two places at a corner
        let mut arcs: HashMap<[u32; 2], Vec<u32>> = HashMap::new();
        let mut loops = Vec::new();
        for t in 0..self.mesh.triangles.len() {
            for k in 0..3 {
                if places[t][k] == u32::MAX {
                    let fan = self.fan(&beside, t, k);
                    self.place(&fan, &mut places)?;
                    loops.push(fan);
                }
            }
        }
        for (t, own) in places.iter().enumerate() {
            self.add(*own, self.mesh.surfaces[t]);
        }
        // Two edges at a corner may lie between the same two places: they share one round, as fine as either needs
        let mut edges = Vec::new();
        let mut steps: HashMap<[u32; 2], usize> = HashMap::new();
        for (t, own) in places.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (own[k], own[(k + 1) % 3]);
                let [from, to] = [k, (k + 1) % 3].map(|k| self.mesh.triangles[t][k]);
                let surface = self.mesh.surfaces[t];
                let other = beside[t][k];
                if other == u32::MAX {
                    self.add([b, a, from], surface);
                    self.add([b, from, to], surface);
                    continue;
                }
                // Each side once, from the triangle with the smaller number
                if (other as usize) < t {
                    continue;
                }
                let theirs = self.mesh.triangles[other as usize];
                let at = |p: u32| theirs.iter().position(|&q| q == p).map(|i| places[other as usize][i]);
                let (Some(c), Some(d)) = (at(from), at(to)) else {
                    return Err(Error::broken("two triangles do not share the side between them"));
                };
                let count = self.steps(t as u32, other, from, to);
                for ends in [key(a, c), key(b, d)] {
                    let most = steps.entry(ends).or_insert(1);
                    *most = count.max(*most);
                }
                edges.push((surface, from, [a, c], to, [b, d]));
            }
        }
        for (surface, from, first, to, second) in edges {
            let one = self.arc(&mut arcs, &steps, from, first);
            let two = self.arc(&mut arcs, &steps, to, second);
            // From one end of the edge to the other, though one round may be finer
            let (m, n) = (one.len() - 1, two.len() - 1);
            let (mut i, mut j) = (0, 0);
            while i < m || j < n {
                if j == n || (i < m && (i + 1) * n <= (j + 1) * m) {
                    self.add([two[j], one[i], one[i + 1]], surface);
                    i += 1;
                } else {
                    self.add([two[j], one[i], two[j + 1]], surface);
                    j += 1;
                }
            }
        }
        for fan in loops {
            self.patch(&fan, &places, &arcs)?;
        }
        let empty = Mesh { points: self.mesh.points.clone(), ..Mesh::default() };
        Ok((std::mem::replace(&mut self.made, empty), places))
    }

    /// For each outer edge the wedge between the places of its triangles and the line where their sides meet, and for each
    /// outer corner the piece up to its tip. They overlap or share their sides.
    fn edges(mut self, places: &Places) -> Result<Mesh> {
        let beside = beside(&self.mesh.triangles);
        let is_sharp = |raw: &Self, bend: f64| bend > 0.0 && raw.beyond(bend) > raw.within;
        let mut seen = vec![[false; 3]; self.mesh.triangles.len()];
        for t in 0..self.mesh.triangles.len() {
            for k in 0..3 {
                let other = beside[t][k];
                let ends = [k, (k + 1) % 3].map(|k| self.mesh.triangles[t][k]);
                if other == u32::MAX || (other as usize) < t {
                    continue;
                }
                let bend = self.bend(t as u32, other, ends[0], ends[1]);
                if !is_sharp(&self, bend) {
                    continue;
                }
                let step = self.meet(&[self.ups[t], self.ups[other as usize]], ends[0])?;
                let theirs = self.mesh.triangles[other as usize];
                let mut rows = Vec::new();
                for (i, p) in ends.into_iter().enumerate() {
                    let j = theirs.iter().position(|&q| q == p).unwrap_or(0);
                    let tip = self.point(self.mesh.points[p as usize] + step * self.distance);
                    rows.push([p, places[t][(k + i) % 3], tip, places[other as usize][j]]);
                }
                let surface = self.mesh.surfaces[t];
                for i in 0..4 {
                    let j = (i + 1) % 4;
                    self.add([rows[0][i], rows[0][j], rows[1][j]], surface);
                    self.add([rows[0][i], rows[1][j], rows[1][i]], surface);
                }
                let [[a, b, c, d], [e, f, g, h]] = [rows[0], rows[1]];
                [[a, c, b], [a, d, c], [e, f, g], [e, g, h]].into_iter().for_each(|t| self.add(t, surface));
            }
        }
        for t in 0..self.mesh.triangles.len() {
            for k in 0..3 {
                if seen[t][k] {
                    continue;
                }
                let fan = self.fan(&beside, t, k);
                fan.all.iter().for_each(|&(t, k)| seen[t as usize][k] = true);
                if fan.closed {
                    self.tip(&fan, places)?;
                }
            }
        }
        Ok(self.made)
    }

    /// The step to where some sides around a point meet.
    fn meet(&self, ups: &[Vec3], p: u32) -> Result<Vec3> {
        let sides: Vec<(Vec3, f64)> = ups.iter().map(|up| (*up, 1.0)).collect();
        let loose = self.within / self.distance;
        match lift(&sides, loose) {
            Some((step, off)) if off <= loose.max(1e-9) && long(step) <= FARTHEST => Ok(step),
            _ => Err(self.no_tip(p, ups.len())),
        }
    }

    fn no_tip(&self, p: u32, sides: usize) -> Error {
        let p = self.mesh.points[p as usize];
        Error::refused(format!(
            "at ({}, {}, {}) {sides} sides do not meet in one point {} mm away, or too far off; take round corners",
            p.x, p.y, p.z, self.distance
        ))
    }

    /// The piece at a corner whose edges all bend outwards.
    fn tip(&mut self, fan: &Fan, places: &Places) -> Result<()> {
        let count = fan.all.len();
        let bends: Vec<f64> = (0..count).map(|i| self.next_bend(fan, i)).collect();
        let sharp: Vec<usize> = (0..count).filter(|&i| bends[i] > 0.0 && self.beyond(bends[i]) > self.within).collect();
        if sharp.len() < 3 || bends.iter().any(|&bend| bend < 0.0 && self.beyond(bend) > self.within) {
            return Ok(());
        }
        let here = self.mesh.points[fan.p as usize];
        let up = |i: usize| self.ups[fan.all[i % count].0 as usize];
        let all: Vec<Vec3> = (0..count).map(up).collect();
        let meets = sharp.iter().map(|&i| self.meet(&[up(i), up(i + 1)], fan.p)).collect::<Result<Vec<_>>>()?;
        let tip = here + self.meet(&all, fan.p)? * self.distance;
        let tip = self.point(tip);
        let meets: Vec<u32> = meets.into_iter().map(|step| self.point(here + step * self.distance)).collect();
        let surface = self.mesh.surfaces[fan.all[0].0 as usize];
        for (i, &edge) in sharp.iter().enumerate() {
            // From this edge over the side behind it to the next edge
            let (t, k) = fan.all[(edge + 1) % count];
            let own = places[t as usize][k];
            let (one, two) = (meets[i], meets[(i + 1) % meets.len()]);
            for t in [[tip, one, own], [tip, own, two], [fan.p, own, one], [fan.p, two, own]] {
                self.add(t, surface);
            }
        }
        Ok(())
    }

    /// How the skin bends between a triangle of a fan and the next one.
    fn next_bend(&self, fan: &Fan, i: usize) -> f64 {
        let ((t, k), (next, _)) = (fan.all[i], fan.all[(i + 1) % fan.all.len()]);
        // The side between them runs out of the corner in the next one
        self.bend(next, t, fan.p, self.mesh.triangles[t as usize][(k + 2) % 3])
    }

    pub fn add(&mut self, t: [u32; 3], surface: u32) {
        if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
            self.made.triangles.push(t);
            self.made.surfaces.push(surface);
        }
    }

    pub fn point(&mut self, p: Vec3) -> u32 {
        self.made.points.push(p);
        self.made.points.len() as u32 - 1
    }

    /// The triangles around a corner, counter-clockwise seen from outside, each with the number of the corner in it. An open
    /// fan begins at the border.
    fn fan(&self, beside: &[[u32; 3]], t: usize, k: usize) -> Fan {
        let p = self.mesh.triangles[t][k];
        let at = |t: u32| (t, self.mesh.triangles[t as usize].iter().position(|&q| q == p).unwrap_or(0));
        let first = (t as u32, k);
        let mut all = vec![first];
        let most = self.mesh.triangles.len();
        // On over the side that ends in the corner
        while all.len() <= most {
            let (t, k) = all[all.len() - 1];
            let next = beside[t as usize][(k + 2) % 3];
            if next == u32::MAX {
                break;
            }
            if next == first.0 {
                return Fan { p, all, closed: true };
            }
            all.push(at(next));
        }
        let mut before = Vec::new();
        while before.len() <= most {
            let (t, k) = before.last().copied().unwrap_or(first);
            let next = beside[t as usize][k];
            if next == u32::MAX {
                break;
            }
            before.push(at(next));
        }
        before.reverse();
        before.extend(all);
        Fan { p, all: before, closed: false }
    }

    /// How far the skin bends outwards at a side, that runs from one point to another in the first triangle: below 0 for
    /// an inner edge.
    pub fn bend(&self, one: u32, two: u32, from: u32, to: u32) -> f64 {
        let (n, m) = (self.ups[one as usize], self.ups[two as usize]);
        let way = self.mesh.points[to as usize] - self.mesh.points[from as usize];
        let across = n.cross(m);
        across.length().atan2(n.dot(m)).copysign(across.dot(way))
    }

    /// How much farther than asked the corner of two sides with this angle lies.
    fn beyond(&self, bend: f64) -> f64 {
        self.distance * (1.0 / (bend / 2.0).cos().max(1e-9) - 1.0)
    }

    fn steps(&self, one: u32, two: u32, from: u32, to: u32) -> usize {
        let bend = self.bend(one, two, from, to);
        let is_round =
            (bend > 0.0 || self.whole[from as usize] || self.whole[to as usize]) && self.corners == Corners::Round;
        if is_round { ((bend.abs() / self.turn).ceil() as usize).max(1) } else { 1 }
    }

    /// Finds where the corner of each triangle of a fan goes: one place for all, one for each group that nearly agrees, or
    /// one for each.
    fn place(&mut self, fan: &Fan, places: &mut Places) -> Result<()> {
        let here = self.mesh.points[fan.p as usize];
        let side = |&(t, k): &(u32, usize)| {
            let corners = self.mesh.triangles[t as usize].map(|q| self.mesh.points[q as usize]);
            let (a, b) = (corners[(k + 1) % 3] - corners[k], corners[(k + 2) % 3] - corners[k]);
            (self.ups[t as usize], a.cross(b).length().atan2(a.dot(b)).max(1e-9))
        };
        let sides: Vec<(Vec3, f64)> = fan.all.iter().map(side).collect();
        let loose = self.within / self.distance;
        // How the skin bends between each triangle and the next one of the fan
        let count = fan.all.len();
        let last = if fan.closed { count } else { count - 1 };
        let bends: Vec<f64> = (0..last).map(|i| self.next_bend(fan, i)).collect();
        let is_round = |bend: f64| bend > 0.0 && self.beyond(bend) > self.within;
        let whole = lift(&sides, loose);
        if let Some((step, off)) = whole {
            let fits = off <= loose.max(1e-9);
            let far = (long(step) - 1.0) * self.distance;
            let is_right = match self.corners {
                Corners::Sharp => long(step) <= FARTHEST,
                Corners::Round => {
                    far <= self.within || !self.whole[fan.p as usize] && !bends.iter().any(|bend| is_round(*bend))
                }
            };
            if fits && is_right {
                let place = self.point(here + step * self.distance);
                fan.all.iter().for_each(|&(t, k)| places[t as usize][k] = place);
                return Ok(());
            }
        }
        if self.corners == Corners::Sharp {
            return Err(self.no_tip(fan.p, count));
        }
        // Groups end where the skin bends too much for one place
        let first = if fan.closed { bends.iter().position(|bend| self.beyond(bend.abs()) > self.within) } else { None };
        let start = first.map_or(0, |i| i + 1);
        let mut group: Vec<usize> = Vec::new();
        for i in 0..count {
            let own = (start + i) % count;
            group.push(own);
            let ends = i + 1 == count || self.beyond(bends[own].abs()) > self.within;
            if !ends {
                continue;
            }
            let all: Vec<(Vec3, f64)> = group.iter().map(|&i| sides[i]).collect();
            let step = lift(&all, loose)
                .filter(|(step, off)| *off <= loose.max(1e-9) && (long(*step) - 1.0) * self.distance <= self.within);
            if let Some((step, _)) = step {
                let place = self.point(here + step * self.distance);
                for &i in &group {
                    let (t, k) = fan.all[i];
                    places[t as usize][k] = place;
                }
            } else {
                for &i in &group {
                    let (t, k) = fan.all[i];
                    places[t as usize][k] = self.point(here + sides[i].0 * self.distance);
                }
            }
            group.clear();
        }
        Ok(())
    }

    /// The points from one place at a corner to another around the round, with both. Only one when they are the same.
    fn arc(
        &mut self,
        arcs: &mut HashMap<[u32; 2], Vec<u32>>,
        steps: &HashMap<[u32; 2], usize>,
        p: u32,
        [a, b]: [u32; 2],
    ) -> Vec<u32> {
        if a == b {
            return vec![a];
        }
        let ends = key(a, b);
        let mut all = arcs.get(&ends).cloned().unwrap_or_default();
        if all.is_empty() {
            let here = self.mesh.points[p as usize];
            let [from, to] = ends.map(|i| self.made.points[i as usize] - here);
            let steps = steps.get(&ends).copied().unwrap_or(1);
            all.push(ends[0]);
            for i in 1..steps {
                let place = between(from, to, i as f64 / steps as f64);
                all.push(self.point(here + place));
            }
            all.push(ends[1]);
            arcs.insert(ends, all.clone());
        }
        if a > b {
            all.reverse();
        }
        all
    }

    /// Fills the gap at a corner between the places of its triangles.
    fn patch(&mut self, fan: &Fan, places: &Places, arcs: &HashMap<[u32; 2], Vec<u32>>) -> Result<()> {
        let count = fan.all.len();
        let mut ring: Vec<u32> = Vec::new();
        for i in 0..count {
            let (t, k) = fan.all[i];
            let own = places[t as usize][k];
            ring.push(own);
            if i + 1 == count && !fan.closed {
                break;
            }
            let (next, j) = fan.all[(i + 1) % count];
            let theirs = places[next as usize][j];
            if own != theirs {
                let mut all =
                    arcs.get(&key(own, theirs)).cloned().ok_or_else(|| Error::broken("a round edge was lost"))?;
                if own > theirs {
                    all.reverse();
                }
                ring.extend(&all[1..all.len() - 1]);
            }
        }
        let surface = self.mesh.surfaces[fan.all[0].0 as usize];
        if !fan.closed {
            // At a border the gap is flat: a part of a disc around the corner
            ring.dedup();
            for ends in ring.windows(2) {
                self.add([fan.p, ends[0], ends[1]], surface);
            }
            return Ok(());
        }
        // What runs there and back again encloses nothing
        let mut open: Vec<u32> = Vec::new();
        for &p in &ring {
            if open.last() == Some(&p) {
                continue;
            }
            if open.len() >= 2 && open[open.len() - 2] == p {
                open.pop();
            } else {
                open.push(p);
            }
        }
        let mut ring = &open[..];
        while ring.len() >= 2 {
            let last = ring.len() - 1;
            if ring[0] == ring[last] {
                ring = &ring[..last];
            } else if ring.len() >= 3 && ring[1] == ring[last] {
                ring = &ring[1..];
            } else if ring.len() >= 3 && ring[0] == ring[last - 1] {
                ring = &ring[..last];
            } else {
                break;
            }
        }
        if ring.len() < 3 {
            return Ok(());
        }
        let ring = ring.to_vec();
        self.cap(fan, &ring, surface)
    }

    /// Lays a part of a ball into a ring of places around a corner.
    fn cap(&mut self, fan: &Fan, ring: &[u32], surface: u32) -> Result<()> {
        let here = self.mesh.points[fan.p as usize];
        let ways: Vec<Vec3> = ring.iter().map(|&i| self.made.points[i as usize] - here).collect();
        if let ([a, b, c], true) = (ring, self.is_small(&ways)) {
            self.add([*a, *b, *c], surface);
            return Ok(());
        }
        let count = ways.len();
        let sum = ways.iter().fold(Vec3::ZERO, |sum, way| sum + *way);
        let area = (0..count).fold(Vec3::ZERO, |sum, i| sum + ways[i].cross(ways[(i + 1) % count]));
        // The part of the ball that the ring cuts off is as large as what is missing of the angles around the corner
        // (C. F. Gauss, 1827); a ring alone could mean the rest of the ball as well
        let angle = |&(t, k): &(u32, usize)| {
            let corners = self.mesh.triangles[t as usize].map(|q| self.mesh.points[q as usize]);
            let (a, b) = (corners[(k + 1) % 3] - corners[k], corners[(k + 2) % 3] - corners[k]);
            a.cross(b).length().atan2(a.dot(b))
        };
        let missing = TAU - fan.all.iter().map(angle).sum::<f64>();
        let covers = |top: Vec3| -> f64 {
            (0..count).map(|i| solid_angle([top, ways[i], ways[(i + 1) % count]], Vec3::ZERO)).sum()
        };
        let tops = [sum, area, -sum, -area].map(|way| way.unit().filter(|_| long(way) > 1e-6 * self.distance));
        let mut best = (f64::INFINITY, Vec3::ZERO);
        for top in tops.into_iter().flatten() {
            let off = (covers(top) - missing).abs();
            if off < best.0 - 1e-6 {
                best = (off, top);
            }
        }
        let (off, top) = best;
        if off > PI {
            return Err(Error::limit(format!(
                "the round corner at ({}, {}, {}) is too twisted; repair the mesh or make it smoother there",
                here.x, here.y, here.z
            )));
        }
        let reach = ways.iter().map(|way| top.cross(*way).length().atan2(top.dot(*way))).fold(0.0, f64::max);
        // Around a top beside a long or bent ring the rows below would be too coarse
        let turns_far = |i: usize| {
            let [a, b] = [ways[i], ways[(i + 1) % count]].map(|way| way - top * way.dot(top));
            a.cross(b).length().atan2(a.dot(b)) * reach.min(FRAC_PI_2).sin() > 1.5 * self.turn
        };
        if self.whole[fan.p as usize] || reach > FRAC_PI_2 || (0..count).any(turns_far) {
            let tip = self.point(here + top * self.distance);
            let fans = (0..count).map(|i| [tip, ring[i], ring[(i + 1) % count]]).collect();
            let fixed = (0..count).map(|i| key(ring[i], ring[(i + 1) % count])).collect();
            return self.divide(fan.p, fans, &fixed, surface);
        }
        // Closer than around, because the triangles between two rings are slanted
        let rows = ((reach / (0.75 * self.turn)).ceil() as usize).max(1);
        // Rings from the top down, each with as many points as it is long
        let tip = self.point(here + top * self.distance);
        let mut last: Vec<(f64, u32)> = vec![(0.0, tip)];
        for row in 1..=rows {
            let share = row as f64 / rows as f64;
            let own: Vec<(f64, u32)> = if row == rows {
                ring.iter().enumerate().map(|(i, &p)| (i as f64 / count as f64, p)).collect()
            } else {
                let points =
                    ((count as f64 * (share * reach).sin() / reach.sin().max(0.2)).ceil() as usize).clamp(3, count);
                (0..points)
                    .map(|i| {
                        let at = i as f64 / points as f64;
                        let place = at * count as f64;
                        let (i, rest) = (place.floor() as usize % count, place.fract());
                        let rim = between(ways[i], ways[(i + 1) % count], rest);
                        let way = between(top * self.distance, rim, share);
                        (at, self.point(here + way))
                    })
                    .collect()
            };
            self.stitch(&last, &own, surface);
            last = own;
        }
        Ok(())
    }

    /// Divides triangles on the ball around a corner along great circles, until their sides are short enough for the round.
    /// The `fixed` ones stay: something else ends there.
    pub fn divide(&mut self, p: u32, mut left: Vec<[u32; 3]>, fixed: &HashSet<[u32; 2]>, surface: u32) -> Result<()> {
        let here = self.mesh.points[p as usize];
        let far = |points: &[Vec3], ends: [u32; 2]| {
            let [a, b] = ends.map(|q| points[q as usize] - here);
            a.cross(b).length().atan2(a.dot(b))
        };
        // Beside a side that stays no other can become shorter than that
        let longest = fixed.iter().map(|ends| far(&self.made.points, *ends)).fold(0.0, f64::max);
        let most = (1.01 * self.turn).max(1.2 * longest);
        let mut middles: HashMap<[u32; 2], u32> = HashMap::new();
        while let Some(t) = left.pop() {
            let mut marks = [None; 3];
            for k in 0..3 {
                let ends = key(t[k], t[(k + 1) % 3]);
                if far(&self.made.points, ends) > most && !fixed.contains(&ends) {
                    let [a, b] = ends.map(|q| self.made.points[q as usize] - here);
                    let known = middles.get(&ends).copied();
                    let middle = known.unwrap_or_else(|| self.point(here + between(a, b, 0.5)));
                    middles.insert(ends, middle);
                    marks[k] = Some(middle);
                }
            }
            if self.made.points.len() > MOST {
                return Err(Error::limit(
                    "a round corner needs too many points; allow a larger distance from the round",
                ));
            }
            // Begin with a divided side that has none before it
            let first = (0..3).find(|&k| marks[k].is_some() && marks[(k + 2) % 3].is_none()).unwrap_or(0);
            let [a, b, c] = [0, 1, 2].map(|k| t[(first + k) % 3]);
            match [0, 1, 2].map(|k| marks[(first + k) % 3]) {
                [Some(p), None, _] => left.extend([[a, p, c], [p, b, c]]),
                [Some(p), Some(q), None] => left.extend([[p, b, q], [a, p, q], [a, q, c]]),
                [Some(p), Some(q), Some(r)] => left.extend([[a, p, r], [p, b, q], [r, q, c], [p, q, r]]),
                _ => self.add(t, surface),
            }
        }
        Ok(())
    }

    /// Whether three places are so near that one triangle does for the round between them.
    fn is_small(&self, ways: &[Vec3]) -> bool {
        let square = |i: usize, j: usize| (ways[i] - ways[j]).dot(ways[i] - ways[j]);
        let most = square(0, 1).max(square(1, 2)).max(square(2, 0));
        // The middle of an even triangle lies s² / 6 r inside of the ball
        most / (6.0 * self.distance) <= self.within
    }

    /// Triangles between two rings around the same axis; the places of their points run from 0 to 1.
    fn stitch(&mut self, inner: &[(f64, u32)], outer: &[(f64, u32)], surface: u32) {
        if let [(_, tip)] = *inner {
            for i in 0..outer.len() {
                self.add([tip, outer[i].1, outer[(i + 1) % outer.len()].1], surface);
            }
            return;
        }
        let at = |ring: &[(f64, u32)], i: usize| ring[i % ring.len()].0 + if i < ring.len() { 0.0 } else { 1.0 };
        let (mut i, mut j) = (0, 0);
        while i < inner.len() || j < outer.len() {
            let on_inner = j == outer.len() || (i < inner.len() && at(inner, i + 1) < at(outer, j + 1));
            let (a, b) = (inner[i % inner.len()].1, outer[j % outer.len()].1);
            if on_inner {
                i += 1;
                self.add([a, b, inner[i % inner.len()].1], surface);
            } else {
                j += 1;
                self.add([a, b, outer[j % outer.len()].1], surface);
            }
        }
    }
}

/// The triangles around a corner.
struct Fan {
    p: u32,
    all: Vec<(u32, usize)>,
    closed: bool,
}

/// A place on the way around a corner from one step to another: the angle and the length change evenly.
pub fn between(from: Vec3, to: Vec3, share: f64) -> Vec3 {
    let (long, far) = (from.length(), to.length());
    let angle = from.cross(to).length().atan2(from.dot(to));
    if angle < 1e-9 || angle > PI - 1e-9 {
        return from + (to - from) * share;
    }
    let (a, b) = (((1.0 - share) * angle).sin() / angle.sin(), (share * angle).sin() / angle.sin());
    (from * (a / long) + to * (b / far)) * (long + (far - long) * share)
}
