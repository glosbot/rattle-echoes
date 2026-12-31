// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flat faces that go on in nearly the same plane.
//!
//! The same plane computed in two ways, by turning a body and turning it back for example, differs in the last digits or
//! somewhat more, and `Shapes::number` calls two planes one only within 0.000001 mm. A line would stay between two such
//! faces that nobody asked for. So a face becomes a part of the larger one beside it when
//!
//! - their planes lean against each other by at most `LEAN`, 0.00001 rad. That is 0.01 mm on a metre, less than any
//!   machine holds and less than anybody draws;
//! - and no corner of it moves by more than `FAR`, 0.0001 mm: a tenth of what an edge may lie beside its face. So a long
//!   face that leans by less than `LEAN` stays one of its own, as its far end would move too much.
//!
//! Its corners move onto the plane of the larger face, and stay on the other faces around them. A face stays as it is
//! where a corner has no such place, or where a curve is stored for its border.
//!
//! A wall as low as the step between the two planes has no height any more then. Its corners become one, its triangles go,
//! and the body stays closed.

use super::meet::Groups;
use super::slivers::closed_up;
use crate::measure::{Ground, settle};
use crate::{Mesh, Shapes};
use geom::Surface;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// The largest angle between two planes that become one, in radians.
const LEAN: f64 = 1e-5;
/// The farthest that a corner moves, in millimetres.
const FAR: f64 = 1e-4;

/// Triangles that hang together on one plane.
struct Face {
    triangles: Vec<u32>,
    surface: u32,
    /// Where it looks, twice as long as its area.
    normal: Vec3,
    beside: BTreeSet<u32>,
}

/// Makes one face of those that go on in nearly the same plane. Whether a corner has moved.
pub fn united(shapes: &Shapes, mesh: &mut Mesh) -> bool {
    let plane = |number: u32| match shapes.surfaces.get(number as usize) {
        Some(Surface::Plane { frame }) => Some(*frame),
        _ => None,
    };
    let count = mesh.triangles.len();
    let mut sides: Vec<(u32, u32, u32)> = Vec::new();
    for (t, corners) in mesh.triangles.iter().enumerate().filter(|(t, _)| plane(mesh.surfaces[*t]).is_some()) {
        for k in 0..3 {
            let (a, b) = (corners[k], corners[(k + 1) % 3]);
            sides.push((a.min(b), a.max(b), t as u32));
        }
    }
    sides.sort_unstable();
    let pairs = || sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)).filter(|same| same.len() == 2);
    // Nearly always no two planes beside each other are nearly the same, and then nothing else is looked at
    let close = |a: u32, b: u32| {
        let (one, two) = (plane(mesh.surfaces[a as usize]), plane(mesh.surfaces[b as usize]));
        one.zip(two).is_some_and(|(one, two)| one.z.cross(two.z).length() <= LEAN)
    };
    let other = |a: u32, b: u32| mesh.surfaces[a as usize] != mesh.surfaces[b as usize];
    if !pairs().any(|same| other(same[0].2, same[1].2) && close(same[0].2, same[1].2)) {
        return false;
    }
    let mut group = Groups::new(count);
    pairs().filter(|same| !other(same[0].2, same[1].2)).for_each(|same| group.join(same[0].2, same[1].2));
    let mut faces: BTreeMap<u32, Face> = BTreeMap::new();
    for t in (0..count as u32).filter(|&t| plane(mesh.surfaces[t as usize]).is_some()) {
        let face = faces.entry(group.of(t)).or_insert_with(|| Face {
            triangles: Vec::new(),
            surface: mesh.surfaces[t as usize],
            normal: Vec3::ZERO,
            beside: BTreeSet::new(),
        });
        let [a, b, c] = mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
        face.normal = face.normal + (b - a).cross(c - a);
        face.triangles.push(t);
    }
    for same in pairs().filter(|same| other(same[0].2, same[1].2) && close(same[0].2, same[1].2)) {
        let [a, b] = [group.of(same[0].2), group.of(same[1].2)];
        for (own, next) in [(a, b), (b, a)] {
            if let Some(face) = faces.get_mut(&own) {
                face.beside.insert(next);
            }
        }
    }
    let mut around: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (t, corners) in mesh.triangles.iter().enumerate() {
        corners.iter().for_each(|&corner| around.entry(corner).or_default().push(t as u32));
    }
    let mut order: Vec<u32> = faces.keys().copied().collect();
    order.sort_by(|a, b| faces[b].normal.length().total_cmp(&faces[a].normal.length()).then(a.cmp(b)));
    let mut taken: BTreeSet<u32> = BTreeSet::new();
    let mut moved: BTreeSet<u32> = BTreeSet::new();
    for root in order {
        if !taken.insert(root) {
            continue;
        }
        let mut waiting = vec![root];
        while let Some(own) = waiting.pop() {
            for next in faces[&own].beside.iter().copied() {
                if !taken.contains(&next) && take(shapes, mesh, &around, &faces[&root], &faces[&next], &mut moved) {
                    taken.insert(next);
                    waiting.push(next);
                }
            }
        }
    }
    closed_up(mesh, &moved);
    !moved.is_empty()
}

/// Makes a face a part of a larger one, if it lies close enough to its plane.
fn take(
    shapes: &Shapes,
    mesh: &mut Mesh,
    around: &BTreeMap<u32, Vec<u32>>,
    whole: &Face,
    part: &Face,
    moved: &mut BTreeSet<u32>,
) -> bool {
    let Some(Surface::Plane { frame }) = shapes.surfaces.get(whole.surface as usize) else { return false };
    let Some(Surface::Plane { frame: own }) = shapes.surfaces.get(part.surface as usize) else { return false };
    if frame.z.cross(own.z).length() > LEAN
        || whole.normal.dot(part.normal) <= 0.0
        || shapes.borders.iter().any(|border| border.surfaces.contains(&part.surface))
    {
        return false;
    }
    let old: Vec<u32> = part.triangles.iter().map(|&t| mesh.surfaces[t as usize]).collect();
    part.triangles.iter().for_each(|&t| mesh.surfaces[t as usize] = whole.surface);
    let corners: BTreeSet<u32> = part.triangles.iter().flat_map(|&t| mesh.triangles[t as usize]).collect();
    let place = |corner: u32| -> Option<Vec3> {
        let p = mesh.points[corner as usize];
        let height = frame.z.dot(p - frame.origin);
        if height == 0.0 {
            return Some(p);
        }
        let mut numbers: Vec<u32> = around[&corner].iter().map(|&t| mesh.surfaces[t as usize]).collect();
        numbers.sort_unstable();
        numbers.dedup();
        let grounds: Option<Vec<Ground>> =
            numbers.iter().map(|&n| shapes.surfaces.get(n as usize).map(Ground::new)).collect();
        let moved = settle(&grounds?.iter().collect::<Vec<_>>(), p, FAR)?.point;
        ((moved - p).length() <= FAR).then_some(moved)
    };
    let places: Option<Vec<(u32, Vec3)>> = corners.iter().map(|&corner| Some((corner, place(corner)?))).collect();
    match places {
        Some(places) => {
            for (corner, p) in places {
                if mesh.points[corner as usize] != p {
                    moved.insert(corner);
                    mesh.points[corner as usize] = p;
                }
            }
            true
        }
        None => {
            part.triangles.iter().zip(old).for_each(|(&t, number)| mesh.surfaces[t as usize] = number);
            false
        }
    }
}
