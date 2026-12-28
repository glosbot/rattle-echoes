// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Gives every triangle the surface that counts for it and puts the points on theirs.

use super::super::net::Net;
use super::super::piece::{Mark, Piece};
use super::super::skins::{EVEN, Spot};
use super::super::{APART, SAME, SAME_WAY, SNAP, steps, walls};
use super::{Edges, Work};
use crate::Mesh;
use crate::solid::TOLERANCE;
use crate::solid::shape::NONE;
use geom::DISTANCE;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

impl Work<'_> {
    /// The mesh with exact borders and whether each of its triangles is clear, or `None` where one would turn over.
    /// `piece` is what there was before; nothing changes at the points of its rim.
    pub(super) fn finish(mut self, piece: &Piece) -> Option<(Mesh, Vec<Mark>)> {
        let rim = &piece.rim;
        let (mut free, marks) = self.decide();
        // Where one body alone has a point, its edge there is as good as it was
        free.retain(|&point| point as usize >= piece.points.len() || self.spot(point).is_some_and(|spot| spot.met));
        let wall: BTreeSet<usize> = (0..self.marks.len()).filter(|&t| self.is_wall(t)).collect();
        self.place(free, &wall, rim)?;
        let (mesh, marks) = self.without_walls(marks, wall, rim)?;
        // The walls that are put back stand across the direction from which all this is seen
        let own: Vec<usize> = (0..marks.len()).filter(|&t| marks[t].clear).collect();
        let (mesh, marks, copied) = steps::opened(&self.skins, mesh, marks, |point| self.spot(point))?;
        for point in copied {
            self.seen.push(self.seen[point as usize].clone());
        }
        self.straight(Net::new(mesh, marks, rim), own)
    }

    /// Gives the triangles their surfaces. Tells which points may move and which triangles are clear: where nobody can
    /// say what counts everything stays.
    fn decide(&mut self) -> (Vec<u32>, Vec<Mark>) {
        let count = self.mesh.points.len();
        let (mut kept, mut moving) = (vec![false; count], vec![false; count]);
        let mut marks = self.marks.clone();
        for t in (0..self.marks.len()).filter(|&t| self.marks[t].clear) {
            let corners = self.mesh.triangles[t].map(|corner| corner as usize);
            corners.iter().for_each(|&corner| moving[corner] = true);
            match self.counts(t) {
                Some(surface) => self.mesh.surfaces[t] = surface,
                None => {
                    corners.iter().for_each(|&corner| kept[corner] = true);
                    marks[t].clear = false;
                }
            }
        }
        ((0..count as u32).filter(|&i| moving[i as usize] && !kept[i as usize]).collect(), marks)
    }

    /// Whether a triangle is a wall between two skins, or what is left of it: it lies in the surface in which one of them
    /// ends.
    fn is_wall(&self, t: usize) -> bool {
        let [Some(a), Some(b), Some(c)] = self.mesh.triangles[t].map(|corner| self.spot(corner)) else { return false };
        let corners = self.corners(t);
        let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
        let is_on = |rim: &u32| self.skins.off(*rim, middle).is_some_and(|(off, _)| off.abs() <= DISTANCE);
        // An edge below another skin has left no wall at all
        let ends_in =
            |spot: &Spot, rim: &u32| !spot.ending.is_empty() && spot.rims.contains(rim) || spot.hidden.contains(rim);
        a.rims.iter().chain(&a.hidden).any(|rim| [a, b, c].iter().all(|spot| ends_in(spot, rim)) && is_on(rim))
    }

    /// Puts points on the surfaces around them.
    fn place(&mut self, free: Vec<u32>, wall: &BTreeSet<usize>, rim: &BTreeSet<u32>) -> Option<()> {
        let mut around: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); self.mesh.points.len()];
        for t in (0..self.marks.len()).filter(|t| !wall.contains(t)) {
            self.mesh.triangles[t].iter().for_each(|&corner| {
                around[corner as usize].insert(self.mesh.surfaces[t]);
            });
        }
        for &point in &free {
            let i = point as usize;
            if let Some(spot) = self.spot(point).filter(|spot| !spot.fixed) {
                self.mesh.points[i] = self.settled(self.mesh.points[i], spot, &around[i])?;
            }
        }
        self.go_on(free, &around, rim)
    }

    /// Where a point has to be, on the surfaces around it.
    fn settled(&self, p: Vec3, spot: &Spot, around: &BTreeSet<u32>) -> Option<Vec3> {
        let mut on: Vec<u32> = around.iter().copied().collect();
        if !spot.ending.is_empty() {
            // Of the two skins that are one only the other surfaces tell where on it
            let (ending, staying): (Vec<u32>, Vec<u32>) =
                around.iter().filter(|s| !spot.rims.contains(s)).partition(|s| spot.ending.contains(s));
            on = if !spot.flush {
                // At a wall every point belongs to its foot until the wall stands again
                spot.top.difference(&spot.ending).copied().collect()
            } else if ending.len() > 1 || staying.is_empty() {
                ending
            } else {
                staying
            };
            on.truncate(2);
            // Beside two of them at once it is a corner
            on.extend(spot.rims.iter().chain(&spot.rises).take(3 - on.len()));
        }
        if on.len() > 3 {
            return Some(p);
        }
        let off = on.iter().filter_map(|&surface| self.skins.off(surface, p)).map(|(off, _)| off.abs());
        let off = off.fold(0.0, f64::max);
        if off <= EVEN {
            return Some(p);
        }
        let place = self.skins.place(&on, p, 10.0 * APART);
        let place = place.or_else(|| self.skins.place(&[*on.first()?, *on.last()?], p, 10.0 * APART));
        // Where two skins are one, the point can be anywhere on both
        let high = |k: usize| self.skins.height(*on.get(k)?, p, spot.way).map(|height| height.0);
        let is_one = || high(0).zip(high(1)).is_some_and(|(a, b)| (a - b).abs() <= SAME);
        let place = place.or_else(|| if is_one() { self.skins.place(&on[..1], p, 10.0 * APART) } else { None });
        place.or_else(|| (off <= TOLERANCE).then_some(p))
    }

    /// Puts the rest of a border that begins at one of these points on its two surfaces, too: where it stays beside them it
    /// would have a kink.
    fn go_on(&mut self, placed: Vec<u32>, around: &[BTreeSet<u32>], rim: &BTreeSet<u32>) -> Option<()> {
        let edges = Edges::new(&self.mesh).ok()?;
        let mut beside: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for edge in edges.edges.iter().filter(|edge| edge.triangles[1] != NONE) {
            let [a, b] = edge.triangles.map(|t| self.mesh.surfaces[t as usize]);
            if a != b {
                let [u, v] = edge.ends;
                beside.entry(u).or_default().push(v);
                beside.entry(v).or_default().push(u);
            }
        }
        let mut done: BTreeSet<u32> = placed.iter().copied().collect();
        let mut open: Vec<u32> = placed.into_iter().filter(|&point| around[point as usize].len() == 2).collect();
        while let Some(point) = open.pop() {
            for &next in beside.get(&point).into_iter().flatten() {
                let on = &around[next as usize];
                if *on != around[point as usize] || rim.contains(&next) || !done.insert(next) {
                    continue;
                }
                let on: Vec<u32> = on.iter().copied().collect();
                if let Some(place) = self.skins.place(&on, self.mesh.points[next as usize], 10.0 * APART) {
                    self.mesh.points[next as usize] = place;
                    open.push(next);
                }
            }
        }
        Some(())
    }

    /// The mesh without what is left of walls. At a corner beside one the points near it become one before.
    fn without_walls(
        &mut self,
        marks: Vec<Mark>,
        mut wall: BTreeSet<usize>,
        rim: &BTreeSet<u32>,
    ) -> Option<(Mesh, Vec<Mark>)> {
        let count = self.mesh.points.len() as u32;
        let mut net = Net::new(std::mem::take(&mut self.mesh), marks, rim);
        for corner in
            (0..count).filter(|&point| self.spot(point).is_some_and(|spot| spot.rims.len() + spot.rises.len() > 1))
        {
            if net.around(corner).iter().any(|t| wall.contains(t)) {
                walls::gather(&mut net, &mut wall, corner);
            }
        }
        walls::remove(&mut net, wall).is_empty().then(|| net.done())
    }

    /// Mends the triangles that look another way than their surface. `None` when one stays turned over, or lies farther
    /// beside its surface than any facet.
    fn straight(&self, mut net: Net, own: Vec<usize>) -> Option<(Mesh, Vec<Mark>)> {
        // To the outside, as at one of the corners. At a sharp edge that one may be known from the other face only
        let off = |surface: u32, p: Vec3, corner: u32| {
            let (off, normal) = self.skins.off(surface, p)?;
            let along = normal.dot(self.spot(corner)?.way);
            let along = if along.abs() > SAME_WAY { along } else { normal.dot(self.skins.way(p, surface)?) };
            Some((off, normal * along.signum()))
        };
        walls::straighten(&mut net, own.clone(), off);
        for t in own.into_iter().filter(|&t| !net.is_gone(t)) {
            let corners = net.mesh.triangles[t].map(|corner| net.mesh.points[corner as usize]);
            let across = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            let longest = (0..3).map(|k| (corners[(k + 1) % 3] - corners[k]).length()).fold(0.0, f64::max);
            let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
            let (beside, way) = off(net.mesh.surfaces[t], middle, net.mesh.triangles[t][0])?;
            if across.dot(way) < -SNAP * longest || beside.abs() > APART {
                return None;
            }
        }
        Some(net.done())
    }
}
