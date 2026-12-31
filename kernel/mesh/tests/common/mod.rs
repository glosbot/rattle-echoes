// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Meshes that several tests need.
#![allow(dead_code)]

use body::Mesh;
use num::Vec3;

/// A box by its two corners, with one surface number for each side.
pub fn cuboid(low: [f64; 3], high: [f64; 3]) -> Mesh {
    let points = (0..8)
        .map(|i| {
            let pick = |k: usize| if i >> k & 1 == 1 { high[k] } else { low[k] };
            Vec3::new(pick(0), pick(1), pick(2))
        })
        .collect();
    let sides = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let triangles: Vec<[u32; 3]> = sides.iter().flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]]).collect();
    let surfaces = (0..12).map(|i| i / 2).collect();
    Mesh { points, triangles, surfaces }
}

/// All of them in one mesh, as they lie.
pub fn heap(meshes: &[Mesh]) -> Mesh {
    let mut all = Mesh::default();
    for mesh in meshes {
        let first = all.points.len() as u32;
        all.points.extend(&mesh.points);
        all.triangles.extend(mesh.triangles.iter().map(|t| t.map(|corner| corner + first)));
        all.surfaces.extend(&mesh.surfaces);
    }
    all
}

/// Turned around x, then y, then z.
pub fn turned(mesh: &Mesh, x: f64, y: f64, z: f64) -> Mesh {
    let turn = |p: Vec3| {
        let p = Vec3::new(p.x, p.y * x.cos() - p.z * x.sin(), p.y * x.sin() + p.z * x.cos());
        let p = Vec3::new(p.x * y.cos() + p.z * y.sin(), p.y, p.z * y.cos() - p.x * y.sin());
        Vec3::new(p.x * z.cos() - p.y * z.sin(), p.x * z.sin() + p.y * z.cos(), p.z)
    };
    Mesh { points: mesh.points.iter().map(|p| turn(*p)).collect(), ..mesh.clone() }
}

/// In mm³, between the triangles.
pub fn volume(mesh: &Mesh) -> f64 {
    let of = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        a.dot(b.cross(c)) / 6.0
    };
    mesh.triangles.iter().map(of).sum()
}

/// A ball of `rows` times twice as many facets, turned a little so that nothing lies along an axis.
pub fn ball(centre: Vec3, radius: f64, rows: u32) -> Mesh {
    let mut mesh = Mesh::default();
    let columns = 2 * rows;
    let place = |i: u32, j: u32| {
        let (up, round) = (
            f64::from(i) / f64::from(rows) * std::f64::consts::PI,
            f64::from(j) / f64::from(rows) * std::f64::consts::PI,
        );
        Vec3::new(up.sin() * round.cos(), up.sin() * round.sin(), up.cos()) * radius
    };
    mesh.points.push(place(0, 0));
    for i in 1..rows {
        mesh.points.extend((0..columns).map(|j| place(i, j)));
    }
    mesh.points.push(place(rows, 0));
    let at = |i: u32, j: u32| {
        if i == 0 {
            0
        } else if i == rows {
            1 + (rows - 1) * columns
        } else {
            1 + (i - 1) * columns + j % columns
        }
    };
    for i in 0..rows {
        for j in 0..columns {
            if i > 0 {
                mesh.triangles.push([at(i, j), at(i + 1, j), at(i, j + 1)]);
            }
            if i + 1 < rows {
                mesh.triangles.push([at(i, j + 1), at(i + 1, j), at(i + 1, j + 1)]);
            }
        }
    }
    mesh.surfaces = vec![0; mesh.triangles.len()];
    let mut mesh = turned(&mesh, 0.3, 0.7, 1.1);
    mesh.points.iter_mut().for_each(|p| *p = *p + centre);
    mesh
}
