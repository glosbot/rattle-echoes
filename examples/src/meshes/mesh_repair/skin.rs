// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What designs about faulty meshes need to show them: single triangles as they are, the borders and crossings of a mesh
//! as lines, and a mesh sawn open.

use crate::draw::line;
use echoes_kernel::meshes::to_body::flat;
use echoes_kernel::{Body, Mesh, Result, Shapes, Vec3, curve::Segment};
use std::collections::{BTreeMap, BTreeSet};

fn corners(mesh: &Mesh, t: &[u32; 3]) -> [Vec3; 3] {
    t.map(|i| mesh.points[i as usize])
}

/// Adds a triangle with three points of its own.
pub(in crate::meshes) fn add(mesh: &mut Mesh, triangle: [Vec3; 3], surface: u32) {
    let first = mesh.points.len() as u32;
    mesh.points.extend(triangle);
    mesh.triangles.push([first, first + 1, first + 2]);
    mesh.surfaces.push(surface);
}

/// Several meshes in one list, as a file has them: nothing is joined. Each part gets its number as surface number.
pub(in crate::meshes) fn heap(parts: &[Mesh]) -> Mesh {
    let mut all = Mesh::default();
    for (number, part) in parts.iter().enumerate() {
        for t in &part.triangles {
            add(&mut all, corners(part, t), number as u32);
        }
    }
    all
}

/// The chosen triangles, each by itself and lifted by `lift` to the side it looks to, so that faults can be drawn.
pub(in crate::meshes) fn soup(
    shapes: &mut Shapes,
    mesh: &Mesh,
    lift: f64,
    keep: impl Fn(usize) -> bool,
) -> Result<Body> {
    let mut own = Mesh::default();
    for (i, t) in mesh.triangles.iter().enumerate() {
        let [a, b, c] = corners(mesh, t);
        let across = (b - a).cross(c - a);
        if keep(i) && across.length() > 1e-6 {
            let up = across * (lift / across.length());
            add(&mut own, [a + up, b + up, c + up], 0);
        }
    }
    Ok(Body { solid: false, ..flat(shapes, &own, 1e-6)? })
}

/// Sides that only one triangle has: the rim of a hole, or a seam that does not meet.
pub(in crate::meshes) fn borders(mesh: &Mesh) -> Result<Vec<Segment>> {
    let key = |p: Vec3| [p.x, p.y, p.z].map(|x| (x * 1e3).round() as i64);
    let mut sides = BTreeMap::new();
    for t in &mesh.triangles {
        let c = corners(mesh, t);
        for k in 0..3 {
            let (a, b) = (c[k], c[(k + 1) % 3]);
            if key(a) != key(b) {
                let side = (key(a).min(key(b)), key(a).max(key(b)));
                sides.entry(side).or_insert((a, b, 0)).2 += 1;
            }
        }
    }
    sides.values().filter(|side| side.2 == 1).map(|side| line(side.0, side.1)).collect()
}

/// The lines along which triangles of the mesh go through each other.
pub(in crate::meshes) fn crossings(mesh: &Mesh) -> Result<Vec<Segment>> {
    let mut seen = BTreeSet::new();
    let mut lines = Vec::new();
    for touch in echoes_kernel::meshes::unclean::touches(mesh)? {
        let [a, b] = touch.triangles.map(|i| corners(mesh, &mesh.triangles[i as usize]));
        let mut ends: Vec<Vec3> = Vec::new();
        for (one, other) in [(a, b), (b, a)] {
            let normal = (other[1] - other[0]).cross(other[2] - other[0]);
            for k in 0..3 {
                let (from, to) = (one[k], one[(k + 1) % 3]);
                let [u, v] = [from, to].map(|p| (p - other[0]).dot(normal));
                if u * v > 0.0 || u == v {
                    continue;
                }
                let at = from + (to - from) * (u / (u - v));
                let inside = (0..3).all(|j| {
                    let side = other[(j + 1) % 3] - other[j];
                    side.cross(at - other[j]).dot(normal) >= -1e-7 * normal.dot(normal)
                });
                if inside {
                    ends.push(at);
                }
            }
        }
        let pairs = ends.iter().flat_map(|p| ends.iter().map(move |q| (*p, *q)));
        let Some((p, q)) = pairs.max_by(|x, y| (x.0 - x.1).length().total_cmp(&(y.0 - y.1).length())) else {
            continue;
        };
        let key = |p: Vec3| [p.x, p.y, p.z].map(|x| (x * 100.0).round() as i64);
        if (p - q).length() > 0.3 && seen.insert((key(p).min(key(q)), key(p).max(key(q)))) {
            lines.push(line(p, q)?);
        }
    }
    Ok(lines)
}

/// What lies behind the upright plane y = `at`, without new faces: what is inside becomes visible.
pub(in crate::meshes) fn opened(mesh: &Mesh, at: f64) -> Mesh {
    let mut kept = Mesh::default();
    for (t, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let c = corners(mesh, t);
        let mut part = Vec::new();
        for k in 0..3 {
            let (a, b) = (c[k], c[(k + 1) % 3]);
            if a.y >= at {
                part.push(a);
            }
            if (a.y - at) * (b.y - at) < 0.0 {
                part.push(a + (b - a) * ((at - a.y) / (b.y - a.y)));
            }
        }
        for k in 2..part.len() {
            add(&mut kept, [part[0], part[k - 1], part[k]], surface);
        }
    }
    kept
}

/// The mesh shifted.
pub(in crate::meshes) fn placed(mesh: &Mesh, by: Vec3) -> Mesh {
    Mesh { points: mesh.points.iter().map(|p| *p + by).collect(), ..mesh.clone() }
}

/// The volume that the triangles enclose.
pub(in crate::meshes) fn volume(mesh: &Mesh) -> f64 {
    let six = mesh.triangles.iter().map(|t| {
        let [a, b, c] = corners(mesh, t);
        a.dot(b.cross(c))
    });
    six.sum::<f64>() / 6.0
}
