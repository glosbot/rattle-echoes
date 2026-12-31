// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Gives a speck of one surface that lies on the face beside it to that face.
//!
//! A ball touches a plane in a point. Around it the facets of the ball lie closer to the plane than what touches: 0.001 mm
//! beside the point a ball of 6 mm is 0.0000001 mm above it. A cut that ends there can leave some of these facets as a
//! face of their own, 0.002 mm wide, which no shape asks for.

use super::TOUCHING;
use super::beneath::sides_of;
use super::meet::Groups;
use crate::Mesh;
use geom::Surface;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// The largest speck, in millimetres.
const WIDE: f64 = 0.1;
/// Two faces look the same way when the angle between them has a larger cosine.
const SAME_WAY: f64 = 0.95;

/// The triangles of a speck, and those beyond its border.
type Speck = (Vec<u32>, Vec<u32>);

/// Gives each face that is no wider than a speck, and lies wholly on a face beside it that looks the same way, the surface
/// of that one: closer than what touches there are no two skins.
pub fn without_specks(surfaces: &[Surface], mesh: &mut Mesh) {
    let mut done = BTreeSet::new();
    for (own, beyond) in specks(mesh) {
        // Of two beside each other the second one stays
        if beyond.iter().any(|t| done.contains(t)) {
            continue;
        }
        if let Some(other) = one_skin(surfaces, mesh, &own, &beyond) {
            own.iter().for_each(|&t| mesh.surfaces[t as usize] = other);
            done.extend(own);
        }
    }
}

/// All faces of small triangles alone that are small themselves.
fn specks(mesh: &Mesh) -> Vec<Speck> {
    let at = |t: u32| mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
    let is_small = |t: u32| {
        let [a, b, c] = at(t);
        (b - a).length() <= WIDE && (c - a).length() <= WIDE
    };
    let count = mesh.triangles.len() as u32;
    let small: Vec<bool> = (0..count).map(is_small).collect();
    if !small.contains(&true) {
        return Vec::new();
    }
    let sides = sides_of(mesh);
    let pairs = || {
        let both = sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)).filter(|same| same.len() == 2);
        both.map(|same| (same[0].2, same[1].2)).filter(|&(a, b)| small[a as usize] || small[b as usize])
    };
    let is_same = |a: u32, b: u32| mesh.surfaces[a as usize] == mesh.surfaces[b as usize];
    let mut group = Groups::new(count as usize);
    pairs().filter(|&(a, b)| is_same(a, b)).for_each(|(a, b)| group.join(a, b));
    let mut faces: BTreeMap<u32, Speck> = BTreeMap::new();
    for t in (0..count).filter(|&t| small[t as usize]) {
        faces.entry(group.of(t)).or_default().0.push(t);
    }
    // A face with a triangle that is not small is none
    for t in (0..count).filter(|&t| !small[t as usize]) {
        faces.remove(&group.of(t));
    }
    for (a, b) in pairs().filter(|&(a, b)| !is_same(a, b)) {
        for (own, next) in [(a, b), (b, a)] {
            if let Some(face) = faces.get_mut(&group.of(own)) {
                face.1.push(next);
            }
        }
    }
    let is_near = |face: &Speck| {
        let first = at(face.0[0])[0];
        face.0.iter().all(|&t| at(t).iter().all(|p| (*p - first).length() <= WIDE))
    };
    faces.into_values().filter(is_near).collect()
}

/// The surface beside a small face on which all of it lies, looking the same way.
fn one_skin(surfaces: &[Surface], mesh: &Mesh, own: &[u32], beyond: &[u32]) -> Option<u32> {
    let across = |triangles: &mut dyn Iterator<Item = &u32>| {
        triangles.fold(Vec3::ZERO, |sum, &t| {
            let [a, b, c] = mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
            sum + (b - a).cross(c - a)
        })
    };
    let way = across(&mut own.iter());
    let others: BTreeSet<u32> = beyond.iter().map(|&t| mesh.surfaces[t as usize]).collect();
    others.into_iter().find(|&other| {
        let beside = across(&mut beyond.iter().filter(|&&t| mesh.surfaces[t as usize] == other));
        let corners = || own.iter().flat_map(|&t| mesh.triangles[t as usize]).map(|i| mesh.points[i as usize]);
        way.dot(beside) > SAME_WAY * way.length() * beside.length()
            && surfaces
                .get(other as usize)
                .is_some_and(|surface| corners().all(|p| surface.nearest(p).distance.abs() <= TOUCHING))
    })
}
