// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts points where two surfaces touch.

use super::super::APART;
use super::super::skins::SAME_FACET;
use super::{Edges, SHORT, Seen, Work};
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

impl Work<'_> {
    /// Puts a point where two skins touch, or cross in two borders.
    pub(super) fn put_touches(&mut self) -> Option<()> {
        let mut found: Vec<(Vec3, [u32; 2], Vec3)> = Vec::new();
        for t in self.zone() {
            let [Some(a), Some(b), Some(c)] = self.mesh.triangles[t].map(|corner| self.spot(corner)) else { continue };
            let near: BTreeSet<u32> = [a, b, c].iter().flat_map(|spot| spot.near.iter().copied()).collect();
            let near: Vec<u32> = near.into_iter().collect();
            for (i, &one) in near.iter().enumerate() {
                for &two in &near[i + 1..] {
                    // Seen from the corners at which both are close to each other
                    let corners = self.corners(t);
                    let close = [a, b, c].map(|spot| spot.near.contains(&one) && spot.near.contains(&two));
                    let count = close.iter().filter(|close| **close).count();
                    let sum =
                        corners.iter().zip(close).filter(|(_, close)| *close).fold(Vec3::ZERO, |sum, (p, _)| sum + *p);
                    if count > 0
                        && let Some(p) = self.skins.touch(corners, sum / count as f64, [one, two], a.way)
                        && found.iter().all(|(other, ..)| (*other - p).length() > SHORT)
                    {
                        found.push((p, [one, two], a.way));
                    }
                }
            }
        }
        for (p, pair, way) in found {
            self.put(p, pair, way)?;
        }
        Some(())
    }

    /// Puts a point where a border runs into an edge that a body had before: there one skin begins to cover the edge of the
    /// other one.
    pub(super) fn put_ends(&mut self) -> Option<()> {
        let mut reach: BTreeMap<u32, f64> = BTreeMap::new();
        for t in self.zone() {
            for k in 0..3 {
                let [a, b] = [k, (k + 1) % 3].map(|k| self.mesh.triangles[t][k]);
                let length = (self.mesh.points[a as usize] - self.mesh.points[b as usize]).length();
                for point in [a, b] {
                    let longest = reach.entry(point).or_insert(0.0);
                    *longest = longest.max(length);
                }
            }
        }
        let mut found: Vec<(Vec3, [u32; 2], Vec3)> = Vec::new();
        for (point, reach) in reach {
            let Some(spot) = self.spot(point).filter(|spot| !spot.flush) else { continue };
            let near: Vec<u32> = spot.near.iter().copied().collect();
            for &rim in spot.rims.iter().chain(&spot.hidden) {
                for (i, &one) in near.iter().enumerate() {
                    for &two in &near[i + 1..] {
                        let start = self.mesh.points[point as usize];
                        let Some(p) = self.skins.place(&[one, two, rim], start, 2.0 * reach) else { continue };
                        let there = self.skins.spot(p, spot.way, &[rim]);
                        if there
                            .is_some_and(|there| there.flush && there.top.contains(&one) && there.top.contains(&two))
                            && found.iter().all(|(other, ..)| (*other - p).length() > SHORT)
                        {
                            found.push((p, [one, two], spot.way));
                        }
                    }
                }
            }
        }
        for (p, pair, way) in found {
            self.put(p, pair, way)?;
        }
        Some(())
    }

    /// Puts a point where two surfaces touch into the triangle or on the edge where it is.
    fn put(&mut self, p: Vec3, pair: [u32; 2], way: Vec3) -> Option<()> {
        let above = self.skins.height(pair[0], p, way)?.1;
        // For each edge of a triangle how far the point is on its inner side, seen from above, and how high above it
        let inside = |t: usize| {
            let corners = self.corners(t);
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).unit()?;
            let high = normal.dot(p - corners[0]).abs();
            let foot = p - above * (normal.dot(p - corners[0]) / normal.dot(above));
            let sides = [0, 1, 2].map(|k| {
                let side = corners[(k + 1) % 3] - corners[k];
                normal.cross(side).dot(foot - corners[k]) / side.length()
            });
            (normal.dot(above) > SAME_FACET && high < 10.0 * APART).then_some((sides, high))
        };
        let least = |inside: &[f64; 3]| inside.iter().copied().fold(f64::INFINITY, f64::min);
        let own = self.zone().filter_map(|t| Some((t, inside(t)?)));
        let nearest = own.max_by(|a, b| least(&a.1.0).total_cmp(&least(&b.1.0)));
        let Some((t, (inside, _))) = nearest.filter(|(_, (inside, _))| least(inside) > -SHORT) else {
            return Some(());
        };
        let corners = self.mesh.triangles[t];
        let edge = (0..3).min_by(|&a, &b| inside[a].total_cmp(&inside[b])).filter(|&k| inside[k] < SHORT);
        let rims: Vec<u32> = edge.map_or(Vec::new(), |k| self.common_rims([corners[k], corners[(k + 1) % 3]]));
        let on_rim = rims.first().and_then(|&rim| self.skins.place(&[pair[0], rim], p, APART));
        let p = on_rim.unwrap_or(p);
        let Some(mut spot) = self.skins.spot(p, way, &rims) else { return Some(()) };
        if pair.iter().all(|surface| !spot.top.contains(surface)) {
            return Some(());
        }
        spot.top.extend(pair);
        spot.fixed = true;
        if let Some(corner) = corners.into_iter().find(|&c| (self.mesh.points[c as usize] - p).length() < SHORT) {
            self.mesh.points[corner as usize] = p;
            self.seen[corner as usize] = Seen::Clear(Box::new(spot));
            return Some(());
        }
        let edges = Edges::new(&self.mesh).ok()?;
        let number = self.add(p, Seen::Clear(Box::new(spot)));
        match edge {
            Some(k) => self.apply(&edges, &BTreeMap::from([(edges.of[t][k], number)]), &BTreeMap::new()),
            None => self.apply(&edges, &BTreeMap::new(), &BTreeMap::from([(t, number)])),
        }
        Some(())
    }
}
