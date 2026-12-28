// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which triangles of a result show that its facets crossed where the surfaces hardly do.
//!
//! Most bodies have none, so nothing is looked at that lies away from the borders between the bodies that went in.

use super::skins::{Part, Skins};
use super::{APART, FLAT, SAME_WAY, SNAP};
use crate::Mesh;
use crate::solid::shape::{Edges, NONE};
use geom::Surface;
use num::Vec3;
use std::collections::BTreeMap;

/// So far beside the place where the surfaces cross, in mm, a border of facets can be another one.
const BESIDE: f64 = 0.05;
/// A surface that more than one body has.
const SHARED: u32 = u32::MAX - 1;

/// The triangles of crumbs, faces that lie on a face beside them, and those beside a border that is not where the
/// surfaces cross. In order, and empty when the mesh is not whole.
pub fn wrong(skins: &Skins, parts: &[Part], mesh: &Mesh) -> Vec<u32> {
    let mut wrong = Vec::new();
    let mut beside: Vec<(u32, u32)> = Vec::new();
    for (ends, triangles) in borders(skins, parts, mesh) {
        let sides = triangles.map(|t| mesh.surfaces[t as usize]);
        let at_ends = ends.map(|end| Pair::at(skins, mesh.points[end as usize], sides));
        if at_ends.iter().flatten().any(|pair| pair.is_loose() || pair.is_touch(skins, sides)) {
            wrong.extend(triangles);
        }
        if at_ends.iter().all(|pair| pair.as_ref().is_some_and(Pair::is_beside)) {
            let on = |k: usize| (triangles[k], sides[1 - k]);
            beside.extend([on(0), on(1)].into_iter().filter(|&(t, other)| lies_beside(skins, mesh, t, other)));
        }
    }
    if !beside.is_empty() {
        wrong.extend(crumbs(skins, mesh, beside));
    }
    wrong.sort_unstable();
    wrong.dedup();
    wrong
}

/// The edges between surfaces of two bodies at which both sides look in about the same direction, with their triangles.
/// The edges that a body had before are not the matter here.
fn borders(skins: &Skins, parts: &[Part], mesh: &Mesh) -> Vec<([u32; 2], [u32; 2])> {
    let part_of = part_of(skins.surfaces.len(), parts);
    let part = |t: usize| part_of[mesh.surfaces[t] as usize];
    // Only points where surfaces of two bodies meet can have such an edge
    let mut met = vec![NONE; mesh.points.len()];
    for (t, corners) in mesh.triangles.iter().enumerate() {
        for &corner in corners {
            let met = &mut met[corner as usize];
            *met = if *met == NONE || *met == part(t) { part(t) } else { SHARED };
        }
    }
    let mut sides: Vec<([u32; 2], u32)> = Vec::new();
    for (t, corners) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let [a, b] = [corners[k], corners[(k + 1) % 3]];
            if met[a as usize] == SHARED && met[b as usize] == SHARED {
                sides.push(([a.min(b), a.max(b)], t as u32));
            }
        }
    }
    sides.sort_unstable();
    let is_plane = |t: u32| matches!(skins.surfaces[mesh.surfaces[t as usize] as usize], Surface::Plane { .. });
    let mut borders = Vec::new();
    for both in sides.chunk_by(|a, b| a.0 == b.0) {
        let [(ends, a), (_, b)] = *both else { continue };
        let [one, two] = [a, b].map(|t| part(t as usize));
        if mesh.surfaces[a as usize] != mesh.surfaces[b as usize]
            && (one != two || one == SHARED)
            && one != NONE
            && two != NONE
            && !(is_plane(a) && is_plane(b))
            && !is_steep(mesh, [a, b])
        {
            borders.push((ends, [a, b]));
        }
    }
    borders
}

/// For each surface the body that has it.
fn part_of(count: usize, parts: &[Part]) -> Vec<u32> {
    let mut part_of = vec![NONE; count];
    for (i, part) in parts.iter().enumerate() {
        for &surface in &part.mesh.surfaces {
            if let Some(own) = part_of.get_mut(surface as usize) {
                *own = if *own == NONE || *own == i as u32 { i as u32 } else { SHARED };
            }
        }
    }
    part_of
}

/// The triangles of the faces that lie on a surface beside them as a whole. `beside` holds triangles where a face can
/// begin, and that surface.
fn crumbs(skins: &Skins, mesh: &Mesh, beside: Vec<(u32, u32)>) -> Vec<u32> {
    let Ok(edges) = Edges::new(mesh) else { return Vec::new() };
    let mut crumbs = Vec::new();
    // Of each triangle and other surface that was looked at, whether the face goes on where it is no longer beside
    let mut seen: BTreeMap<(u32, u32), bool> = BTreeMap::new();
    for (first, other) in beside {
        if seen.contains_key(&(first, other)) {
            continue;
        }
        let surface = mesh.surfaces[first as usize];
        let (mut own, mut open, mut leaves) = (vec![first], vec![first], false);
        seen.insert((first, other), false);
        while let Some(t) = open.pop().filter(|_| !leaves) {
            let near = edges.of[t as usize].into_iter().flat_map(|edge| edges.edges[edge as usize].triangles);
            for next in near.filter(|&next| next != NONE && mesh.surfaces[next as usize] == surface) {
                match seen.get(&(next, other)) {
                    Some(left) => leaves |= *left,
                    None if lies_beside(skins, mesh, next, other) => {
                        seen.insert((next, other), false);
                        own.push(next);
                        open.push(next);
                    }
                    None => leaves = true,
                }
            }
        }
        if leaves {
            own.iter().for_each(|&t| {
                seen.insert((t, other), true);
            });
        } else {
            crumbs.extend(own);
        }
    }
    crumbs
}

/// Whether a triangle lies so close to a surface that looks the same way that their facets can cross.
fn lies_beside(skins: &Skins, mesh: &Mesh, t: u32, other: u32) -> bool {
    let sides = [mesh.surfaces[t as usize], other];
    let mut corners = mesh.triangles[t as usize].iter().map(|&corner| mesh.points[corner as usize]);
    corners.all(|p| Pair::at(skins, p, sides).is_some_and(|pair| pair.is_beside()))
}

/// Two surfaces at a point.
struct Pair {
    /// The place on both that is next to the point, as far as their directions here tell. The point itself where they
    /// look the same way.
    crossing: Vec3,
    /// How far the point lies beside the one that is farther away.
    off: f64,
    /// Of the angle between them.
    sine: f64,
    cosine: f64,
}

impl Pair {
    fn at(skins: &Skins, p: Vec3, sides: [u32; 2]) -> Option<Pair> {
        let [a, b] = sides.map(|surface| skins.off(surface, p));
        let (a, b) = (a?, b?);
        let (sine, cosine) = (a.1.cross(b.1).length(), a.1.dot(b.1));
        let way = a.1 * (cosine * b.0 - a.0) + b.1 * (cosine * a.0 - b.0);
        let crossing = if sine > 0.0 { p + way / (sine * sine) } else { p };
        Some(Pair { crossing, off: a.0.abs().max(b.0.abs()), sine, cosine: cosine.abs() })
    }

    /// Whether they are so close to each other, and look the same way, that their facets can cross.
    fn is_beside(&self) -> bool {
        self.off <= APART && self.cosine > SAME_WAY
    }

    /// Whether a point on their border lies beside one of them where they cross at a flat angle.
    fn is_loose(&self) -> bool {
        self.off > SNAP && (self.sine < FLAT || self.off > BESIDE * self.sine)
    }

    /// Whether a point on their border lies beside a place where they only touch, as a rod and the ball at its end do:
    /// halfway there the angle is half as large. Where surfaces cross it stays.
    fn is_touch(&self, skins: &Skins, sides: [u32; 2]) -> bool {
        self.off > SNAP
            && self.is_beside()
            && Pair::at(skins, self.crossing, sides).is_some_and(|next| next.sine < 0.75 * self.sine)
    }
}

/// Whether two triangles look in clearly different directions. Of a thin one nobody knows.
pub fn is_steep(mesh: &Mesh, triangles: [u32; 2]) -> bool {
    let [a, b] = triangles.map(|t| {
        let corners = mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
        let across = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        let longest = (0..3).map(|k| (corners[(k + 1) % 3] - corners[k]).length()).fold(0.0, f64::max);
        (across.length() > 0.05 * longest * longest).then(|| across / across.length())
    });
    a.zip(b).is_some_and(|(a, b)| a.dot(b).abs() < 0.8)
}
