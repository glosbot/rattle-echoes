// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Takes out edges that only the last digits have made.
//!
//! Where a ball touches the face above in a point alone, as in a corner whose arc is as large as the ball, a height that
//! is off by 1e-11 mm moves the crossing by 1e-5 mm. Two corners can come out of one then, with an edge between them
//! that no shape asks for. What hung on the rest of its face between them alone, as the facets of the ball around the point
//! can, is given to the face that it lies on.

use body::{Body, Mesh, Shapes, without_specks};
use std::collections::{BTreeMap, BTreeSet};

/// The longest such edge, in millimetres.
const LONG: f64 = 1e-4;
/// How far a corner may lie beside the surfaces of the two that it stands for: a tenth of what an edge may.
const NEAR: f64 = 1e-6;

/// The body with every two such corners made one. What cannot be made one stays as it is.
pub(super) fn swept(shapes: &Shapes, body: Body) -> Body {
    let mesh = &body.mesh;
    let mut found = BTreeSet::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if a < b && (mesh.points[a as usize] - mesh.points[b as usize]).length() < LONG {
                found.insert((a, b));
            }
        }
    }
    if found.is_empty() {
        return body;
    }
    let mut around: BTreeMap<u32, BTreeSet<u32>> =
        found.iter().flat_map(|&(a, b)| [a, b]).map(|p| (p, BTreeSet::new())).collect();
    for (t, surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        for point in t {
            if let Some(surfaces) = around.get_mut(point) {
                surfaces.insert(*surface);
            }
        }
    }
    let mut made = body.clone();
    let mut done = BTreeSet::new();
    // Which point of the new mesh each one of the old mesh is
    let mut now: Vec<u32> = (0..mesh.points.len() as u32).collect();
    for (a, b) in found {
        // Between two corners of the same faces nothing is lost that could be seen, and a third one can wait
        let all: Vec<u32> = around[&a].union(&around[&b]).copied().collect();
        if around[&a].len().max(around[&b].len()) < 3 || done.contains(&a) || done.contains(&b) {
            continue;
        }
        let off = |point: u32| {
            let far =
                |surface: &u32| shapes.surfaces[*surface as usize].nearest(mesh.points[point as usize]).distance.abs();
            all.iter().map(far).fold(0.0, f64::max)
        };
        let (kept, gone) = if off(a) <= off(b) { (a, b) } else { (b, a) };
        if off(kept) > NEAR {
            continue;
        }
        let place = now[gone as usize];
        let next = joined(&made.mesh, now[kept as usize], place);
        if next.check().is_ok() {
            // The last point has taken the place of the one that is gone
            let last = next.points.len() as u32;
            now.iter_mut().filter(|point| **point == last).for_each(|point| *point = place);
            made.mesh = next;
            done.extend([a, b]);
        }
    }
    without_specks(&shapes.surfaces, &mut made.mesh);
    made
}

/// The mesh with one corner in the place of two. The triangles between both go.
fn joined(mesh: &Mesh, kept: u32, gone: u32) -> Mesh {
    let last = mesh.points.len() as u32 - 1;
    let number = |p: u32| {
        let p = if p == gone { kept } else { p };
        // The last point takes the place of the one that goes
        if p == last { gone } else { p }
    };
    let mut points = mesh.points.clone();
    points.swap_remove(gone as usize);
    let mut next = Mesh { points, ..Mesh::default() };
    for (t, surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        if !(t.contains(&kept) && t.contains(&gone)) {
            next.triangles.push(t.map(number));
            next.surfaces.push(*surface);
        }
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::{Frame, Surface};
    use num::Vec3;

    #[test]
    fn two_short_edges_go_both() {
        // A cube of 10 mm with two corners of its top doubled, a hair below them
        let corner = |k: usize, z: f64| Vec3::new([0.0, 10.0, 10.0, 0.0][k], [0.0, 0.0, 10.0, 10.0][k], z);
        let mut points: Vec<Vec3> = [0.0, 10.0].iter().flat_map(|z| (0..4).map(move |k| corner(k, *z))).collect();
        points.extend([1, 3].map(|k| corner(k, 10.0 - 1e-5)));
        let faces: [(&[u32], Vec3); 6] = [
            (&[3, 2, 1, 0], -Vec3::Z),
            (&[4, 5, 6, 7], Vec3::Z),
            (&[0, 1, 8, 5, 4], -Vec3::Y),
            (&[6, 5, 8, 1, 2], Vec3::X),
            (&[2, 3, 9, 7, 6], Vec3::Y),
            (&[4, 7, 9, 3, 0], -Vec3::X),
        ];
        let mut shapes = Shapes::default();
        let mut mesh = Mesh { points, ..Mesh::default() };
        for (number, (around, normal)) in faces.iter().enumerate() {
            let frame = Frame::around(mesh.points[around[0] as usize], *normal).unwrap();
            shapes.surfaces.push(Surface::Plane { frame });
            for two in around[1..].windows(2) {
                mesh.triangles.push([around[0], two[0], two[1]]);
                mesh.surfaces.push(number as u32);
            }
        }
        mesh.check().unwrap();
        let swept = swept(&shapes, Body { mesh, solid: true }).mesh;
        swept.check().unwrap();
        assert_eq!((swept.points.len(), swept.triangles.len()), (8, 12));
        for k in 0..4 {
            assert!([0.0, 10.0].iter().all(|z| swept.points.contains(&corner(k, *z))), "corner {k}");
        }
    }
}
