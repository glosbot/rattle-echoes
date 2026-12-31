// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Facets whose exact surface lies beneath the one beside them, so that only the triangles stick out.
//!
//! A ball at the end of a rod of its own radius touches the rod in a circle and is inside of it on one side of that. A
//! little beside the circle the two are closer together than their facets are to them, and a facet of the ball can come
//! out of the rod. The exact ball does not, so what is seen there is the rod, and the facet gets its surface. Its corners
//! stay where they are: they are as close to the rod as facets of the rod may be.

use crate::Mesh;
use geom::Surface;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// So far beside a surface, in mm, a point is still on it.
const ON: f64 = 1e-6;
/// So far apart, in mm, two surfaces do not cross any more.
const APART: f64 = 1e-5;
/// The sine of the angle up to which two surfaces run along each other, 6 degrees. Where they cross at a larger one,
/// facets are not wrong about which of them lies outside.
const ALONG: f64 = 0.1;

/// The sides of all triangles, each with the smaller corner first and its triangle, sorted.
pub fn sides_of(mesh: &Mesh) -> Vec<(u32, u32, u32)> {
    let mut sides: Vec<(u32, u32, u32)> = Vec::with_capacity(3 * mesh.triangles.len());
    for (t, corners) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (corners[k], corners[(k + 1) % 3]);
            sides.push((a.min(b), a.max(b), t as u32));
        }
    }
    sides.sort_unstable();
    sides
}

/// Gives the facets that only stick out the surface that hides them. In a `join` the outer one of two surfaces is seen,
/// otherwise the inner one. Free surfaces are left out.
pub fn uncover(surfaces: &[Surface], mesh: &mut Mesh, join: bool) {
    let sides = &sides_of(mesh)[..];
    // By the surface of the facet and the one beside it: the facets there, and whether a side lies where the two exact
    // surfaces do not cross. Faces that go over into each other without a kink have their corners on both.
    let mut open: BTreeMap<[u32; 2], (Vec<u32>, bool)> = BTreeMap::new();
    for same in sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)).filter(|same| same.len() == 2) {
        let [t, u] = [same[0].2, same[1].2];
        let [own, other] = [t, u].map(|t| mesh.surfaces[t as usize]);
        // Two that look against each other are the skins of a wall that ends there, and none of them hides the other
        if own == other || across(mesh, t).dot(across(mesh, u)) <= 0.0 {
            continue;
        }
        for (t, pair) in [(t, [own, other]), (u, [other, own])] {
            let Some(pair_of) = Pair::new(surfaces, pair, join) else { continue };
            // Beyond a side on which both surfaces really meet, the other one can have come to its end
            let off = [same[0].0, same[0].1].map(|end| pair_of.is_off(mesh.points[end as usize]));
            if off != [false; 2] {
                let entry = open.entry(pair).or_default();
                entry.0.push(t);
                entry.1 |= off == [true; 2];
            }
        }
    }
    let mut hidden = Vec::new();
    for (pair, (firsts, _)) in open.into_iter().filter(|(_, (_, is_off))| *is_off) {
        let Some(pair_of) = Pair::new(surfaces, pair, join) else { continue };
        let is_on = |ends: [u32; 2]| ends.iter().all(|&end| pair_of.is_on(mesh.points[end as usize]));
        let is_hidden = |t: u32| {
            // Where the facet ends at a third surface, the other one has to end there too
            let sides = beside(mesh, sides, t);
            let mut ends = sides.iter().filter(|(_, u)| u.is_none_or(|u| !pair.contains(&mesh.surfaces[u as usize])));
            ends.all(|(ends, _)| is_on(*ends))
                && pair_of.hides(mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]))
        };
        let mut seen: BTreeSet<u32> = BTreeSet::new();
        for first in firsts {
            // All facets up to the line in which the surfaces meet, or none: they would end where nothing crosses
            let (mut patch, mut is_whole) = (Vec::new(), true);
            let mut waiting = if seen.insert(first) { vec![first] } else { Vec::new() };
            while let Some(t) = waiting.pop() {
                if !is_hidden(t) {
                    is_whole = false;
                    continue;
                }
                patch.push(t);
                let next = beside(mesh, sides, t).into_iter().filter(|side| !is_on(side.0)).filter_map(|side| side.1);
                let next = next.filter(|&u| mesh.surfaces[u as usize] == pair[0]);
                waiting.extend(next.filter(|&u| seen.insert(u)));
            }
            if is_whole {
                hidden.extend(patch.into_iter().map(|t| (t, pair[1])));
            }
        }
    }
    hidden.into_iter().for_each(|(t, cover)| mesh.surfaces[t as usize] = cover);
}

/// Out of the solid, as long as twice the area of a triangle.
fn across(mesh: &Mesh, t: u32) -> Vec3 {
    let [a, b, c] = mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
    (b - a).cross(c - a)
}

/// The sides of a triangle, each with the one triangle beyond it.
fn beside(mesh: &Mesh, sides: &[(u32, u32, u32)], t: u32) -> [([u32; 2], Option<u32>); 3] {
    let corners = mesh.triangles[t as usize];
    [0, 1, 2].map(|k| {
        let (a, b) = (corners[k], corners[(k + 1) % 3]);
        let key = (a.min(b), a.max(b));
        let from = sides.partition_point(|side| (side.0, side.1) < key);
        let mut others = sides[from..].iter().take_while(|side| (side.0, side.1) == key).filter(|side| side.2 != t);
        let first = others.next().map(|side| side.2);
        ([a, b], if others.next().is_none() { first } else { None })
    })
}

/// The surface of a facet and the one that may hide it.
struct Pair<'a> {
    own: &'a Surface,
    cover: &'a Surface,
    join: bool,
}

impl<'a> Pair<'a> {
    fn new(surfaces: &'a [Surface], pair: [u32; 2], join: bool) -> Option<Pair<'a>> {
        let known = |n: u32| surfaces.get(n as usize).filter(|surface| !matches!(surface, Surface::Spline(_)));
        Some(Pair { own: known(pair[0])?, cover: known(pair[1])?, join })
    }

    fn is_on(&self, p: Vec3) -> bool {
        self.cover.nearest(p).distance.abs() <= ON
    }

    /// Whether the exact surfaces are apart beside a point.
    fn is_off(&self, p: Vec3) -> bool {
        let foot = self.own.nearest(p);
        self.cover.nearest(self.own.point(foot.u, foot.v)).distance.abs() > APART
    }

    /// Whether the exact surface of a facet lies beneath the other one everywhere there, seen from outside of the solid.
    fn hides(&self, t: [Vec3; 3]) -> bool {
        // The facets of both are so far beside their surfaces
        if !t.iter().all(|&p| self.cover.nearest(p).distance.abs() <= 2.0 * geom::DISTANCE) {
            return false;
        }
        let [a, b, c] = t;
        let across = (b - a).cross(c - a);
        let mut deepest: f64 = 0.0;
        for p in [a, b, c, (a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0, (a + b + c) / 3.0] {
            let foot = self.own.nearest(p);
            let beyond = self.cover.nearest(self.own.point(foot.u, foot.v));
            let normals = (self.own.normal(foot.u, foot.v), self.cover.normal(beyond.u, beyond.v));
            let (Some(front), Some(normal)) = normals else { return false };
            if normal.cross(front).length() > ALONG {
                return false;
            }
            let front = if across.dot(front) < 0.0 { -front } else { front };
            let over = beyond.distance * normal.dot(front).signum();
            let depth = if self.join { -over } else { over };
            if depth < -ON {
                return false;
            }
            deepest = deepest.max(depth);
        }
        deepest > APART
    }
}
