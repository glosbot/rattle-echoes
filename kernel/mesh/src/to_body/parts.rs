// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The flat patches of a mesh as nodes of a net: their corners, and which of them bend gently into each other.

use super::net::Net;
use super::planes::{Flat, Patch, patches};
use num::Vec3;

/// A patch beside another one.
#[derive(Clone, Copy, Debug)]
pub struct Beside {
    pub patch: u32,
    /// The angle between the two, in radians.
    pub angle: f64,
    /// So long is their common border, in millimetres.
    pub long: f64,
}

/// No more patches than this are looked at together.
const MANY: usize = 300;

/// The patches of a mesh with their neighbours.
pub struct Parts {
    pub net: Net,
    pub patches: Vec<Patch>,
    /// The patch of each triangle.
    pub of: Vec<u32>,
    /// The points of each patch, each once.
    pub corners: Vec<Vec<u32>>,
    /// The neighbours of each patch, each once, by their numbers.
    pub beside: Vec<Vec<Beside>>,
    /// Points that are this near lie on a surface.
    pub near: f64,
    /// Neighbours with a smaller angle between them can be pieces of one round surface.
    pub bend: f64,
}

impl Parts {
    pub fn new(net: Net, near: f64, bend: f64) -> Parts {
        // Where a round surface begins, its first facets are nearly in one plane with the face before it
        let (patches, of) = patches(&net, near / 50.0);
        Parts::made(net, patches, of, near, bend)
    }

    /// Patches that are known already, each with its plane; `of` has the number of the patch of each triangle.
    pub fn with(net: Net, flats: &[Flat], of: Vec<u32>, near: f64, bend: f64) -> Parts {
        let mut patches: Vec<Patch> =
            flats.iter().map(|&flat| Patch { flat, triangles: Vec::new(), area: 0.0 }).collect();
        for (&patch, t) in of.iter().zip(0..) {
            patches[patch as usize].triangles.push(t);
            patches[patch as usize].area += net.normals[t as usize].length() / 2.0;
        }
        Parts::made(net, patches, of, near, bend)
    }

    fn made(net: Net, patches: Vec<Patch>, of: Vec<u32>, near: f64, bend: f64) -> Parts {
        let mut corners = vec![Vec::new(); patches.len()];
        let mut beside = vec![Vec::new(); patches.len()];
        for (number, patch) in patches.iter().enumerate() {
            let own: &mut Vec<u32> = &mut corners[number];
            own.extend(patch.triangles.iter().flat_map(|&t| net.mesh.triangles[t as usize]));
            own.sort_unstable();
            own.dedup();
            let mut others: std::collections::BTreeMap<u32, f64> = std::collections::BTreeMap::new();
            for &t in &patch.triangles {
                for (k, (beyond, _)) in net.beyond[t as usize].iter().enumerate().filter_map(|(k, b)| Some((k, (*b)?)))
                {
                    let other = of[beyond as usize];
                    if other as usize != number {
                        let corners = net.corners(t);
                        *others.entry(other).or_default() += (corners[(k + 1) % 3] - corners[k]).length();
                    }
                }
            }
            let angle = |other: u32| {
                let (a, b) = (patch.flat.normal, patches[other as usize].flat.normal);
                a.cross(b).length().atan2(a.dot(b))
            };
            beside[number] =
                others.into_iter().map(|(patch, long)| Beside { patch, angle: angle(patch), long }).collect();
        }
        Parts { net, patches, of, corners, beside, near, bend }
    }

    pub fn normal(&self, patch: u32) -> Vec3 {
        self.patches[patch as usize].flat.normal
    }

    pub fn point(&self, corner: u32) -> Vec3 {
        self.net.mesh.points[corner as usize]
    }

    /// The places of the corners of a patch.
    pub fn places(&self, patch: u32) -> impl Iterator<Item = Vec3> + '_ {
        self.corners[patch as usize].iter().map(|&corner| self.point(corner))
    }

    /// The middle of the corners of a patch.
    pub fn middle(&self, patch: u32) -> Vec3 {
        self.places(patch).fold(Vec3::ZERO, |sum, p| sum + p) / self.corners[patch as usize].len() as f64
    }

    /// Whether a patch is hardly wider than the points are exact, so that its direction says nothing.
    pub fn is_sliver(&self, patch: u32) -> bool {
        let middle = self.middle(patch);
        let long = self.places(patch).map(|p| (p - middle).length()).fold(0.0, f64::max);
        self.patches[patch as usize].area <= 4.0 * long * self.near
    }

    /// The neighbours that bend gently away from a patch.
    pub fn gentle(&self, patch: u32) -> impl Iterator<Item = u32> + '_ {
        self.beside[patch as usize].iter().filter(|b| b.angle < self.bend).map(|b| b.patch)
    }

    /// The patch and those that are reached from it over at most so many gentle edges.
    pub fn around(&self, patch: u32, steps: usize, free: impl Fn(u32) -> bool) -> Vec<u32> {
        let (mut all, mut from) = (vec![patch], 0);
        let mut seen = std::collections::HashSet::from([patch]);
        for _ in 0..steps {
            let end = all.len();
            for i in from..end {
                for other in self.gentle(all[i]) {
                    if all.len() < MANY && free(other) && seen.insert(other) {
                        all.push(other);
                    }
                }
            }
            from = end;
        }
        all
    }
}
