// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts the corners between roundings that go on into each other, or into a ball at rest, in their exact place.
//!
//! Beside a contact a rounding leaves the wall so slowly that both count as one within the nearness of `body`: an arc
//! for 0.001 mm and more, and a rounding with the bend of its neighbours, which leaves as the third power of the
//! distance, for 0.01 mm and more. So the corner can come out anywhere there, or twice. The contacts are known exactly.

use body::Mesh;
use geom::{DISTANCE, Surface};
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// A corner as it has to be: its place, and two of the surfaces that meet there: those of two roundings that go on into
/// each other, or that of a ball at rest and the face that it touches.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Known {
    pub place: Vec3,
    pub surfaces: [u32; 2],
}

/// How far beside its place a corner is looked for, in mm.
const REACH: f64 = 0.03;
/// How far a corner can be off before this matters, in mm.
const SAME: f64 = 1e-9;

/// Moves corners of a mesh to the known places beside them, and makes one of two that belong to one place. A corner
/// stays where it is when a triangle beside it would turn over.
pub(crate) fn settle(mesh: &mut Mesh, known: &[Known]) {
    for corner in known {
        // Every step takes a point away or puts the only one in its place.
        while step(mesh, corner) {}
    }
}

/// Gives a rounding the crumbs of the old faces that lie on it. Beside a contact its facets and those of the face lie so
/// near to each other that the cut can leave a facet of the old face among those of the rounding, 0.6 mm long and
/// 0.004 mm wide. Such a crumb is a single facet, narrower than an edge may be short, with nothing but one rounding
/// around it, and all its corners lie on that as exactly as those of any facet. `new` are the surfaces of the roundings.
pub(crate) fn claim(mesh: &mut Mesh, surfaces: &[Surface], new: &BTreeSet<u32>) {
    const NARROW: f64 = 0.01;
    let mut crumbs = Vec::new();
    for (number, triangle) in mesh.triangles.iter().enumerate() {
        let [a, b, c] = triangle.map(|p| mesh.points[p as usize]);
        let longest = [b - a, c - b, a - c].map(Vec3::length).into_iter().fold(0.0, f64::max);
        if !new.contains(&mesh.surfaces[number]) && (b - a).cross(c - a).length() < NARROW * longest {
            crumbs.push(number);
        }
    }
    if crumbs.is_empty() {
        return;
    }
    let mut beside = BTreeMap::new();
    for (number, [a, b, c]) in mesh.triangles.iter().enumerate() {
        beside.extend([(*a, *b), (*b, *c), (*c, *a)].map(|side| (side, mesh.surfaces[number])));
    }
    for number in crumbs {
        let [a, b, c] = mesh.triangles[number];
        let around = [(b, a), (c, b), (a, c)].map(|side| beside.get(&side).copied());
        let [Some(one), second, third] = around else { continue };
        if !new.contains(&one) || second != Some(one) || third != Some(one) {
            continue;
        }
        let surface = &surfaces[one as usize];
        if [a, b, c].iter().all(|p| surface.nearest(mesh.points[*p as usize]).distance.abs() < DISTANCE) {
            mesh.surfaces[number] = one;
        }
    }
}

fn step(mesh: &mut Mesh, known: &Known) -> bool {
    let near = |p: Vec3| (p - known.place).length();
    let mut around: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (number, triangle) in mesh.triangles.iter().enumerate() {
        for corner in triangle {
            if near(mesh.points[*corner as usize]) < REACH {
                around.entry(*corner).or_default().push(number);
            }
        }
    }
    // Both surfaces and another one meet there
    let is_corner = |triangles: &Vec<usize>| {
        let surfaces: BTreeSet<u32> = triangles.iter().map(|number| mesh.surfaces[*number]).collect();
        surfaces.len() > 2 && known.surfaces.iter().all(|surface| surfaces.contains(surface))
    };
    let exact = around.keys().copied().find(|p| near(mesh.points[*p as usize]) < SAME);
    let stray = around.iter().find(|(p, triangles)| Some(**p) != exact && is_corner(triangles));
    let Some((&stray, triangles)) = stray else { return false };
    let after =
        |number: usize| mesh.triangles[number].map(|p| if p == stray { known.place } else { mesh.points[p as usize] });
    let stands = |number: &usize| {
        let old = mesh.triangles[*number].map(|p| mesh.points[p as usize]);
        let normal = |[a, b, c]: [Vec3; 3]| (b - a).cross(c - a);
        let (old, new) = (normal(old), normal(after(*number)));
        // A triangle thinner than the nearness has no direction of its own
        old.length() < 1e-9 || old.dot(new) > 0.0
    };
    match exact {
        None => {
            if !triangles.iter().all(stands) {
                return false;
            }
            mesh.points[stray as usize] = known.place;
            false
        }
        Some(exact) => {
            let (gone, kept): (Vec<usize>, Vec<usize>) =
                triangles.iter().partition(|number| mesh.triangles[**number].contains(&exact));
            // The skin stays whole when both have only the two points beside the edge between them in common
            let beside = |p: u32| -> BTreeSet<u32> {
                around[&p].iter().flat_map(|number| mesh.triangles[*number]).filter(|q| *q != p).collect()
            };
            if gone.len() != 2 || beside(stray).intersection(&beside(exact)).count() != 2 || !kept.iter().all(stands) {
                return false;
            }
            for number in kept {
                mesh.triangles[number] = mesh.triangles[number].map(|p| if p == stray { exact } else { p });
            }
            for number in [gone[0].max(gone[1]), gone[0].min(gone[1])] {
                mesh.triangles.remove(number);
                mesh.surfaces.remove(number);
            }
            true
        }
    }
}
