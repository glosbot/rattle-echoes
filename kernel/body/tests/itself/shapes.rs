// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies for the tests: made of flat polygons, or of several bodies in one mesh.

use body::{Body, Mesh, Shapes};
use geom::{Frame, Surface};
use num::{Matrix, Vec3};

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

/// A solid from its corners and its triangles, each on a plane of its own unless it is that of another one.
pub fn triangles(shapes: &mut Shapes, points: &[Vec3], triangles: &[[u32; 3]]) -> Body {
    let mut mesh = Mesh { points: points.to_vec(), ..Mesh::default() };
    for t in triangles {
        let [a, b, c] = t.map(|i| points[i as usize]);
        let frame = Frame::around(a, (b - a).cross(c - a)).unwrap();
        mesh.triangles.push(*t);
        mesh.surfaces.push(shapes.number(Surface::Plane { frame }));
    }
    Body { mesh, solid: true }
}

pub fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Body {
    let points: Vec<Vec3> = (0..8)
        .map(|i| {
            v(
                if i & 1 == 0 { low.x } else { high.x },
                if i & 2 == 0 { low.y } else { high.y },
                if i & 4 == 0 { low.z } else { high.z },
            )
        })
        .collect();
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let list: Vec<[u32; 3]> = quads.iter().flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]]).collect();
    triangles(shapes, &points, &list)
}

/// All in one mesh, without any operation.
pub fn heap(bodies: &[&Body]) -> Body {
    let mut mesh = Mesh::default();
    for body in bodies {
        let first = mesh.points.len() as u32;
        mesh.points.extend(&body.mesh.points);
        mesh.triangles.extend(body.mesh.triangles.iter().map(|t| t.map(|i| i + first)));
        mesh.surfaces.extend(&body.mesh.surfaces);
    }
    Body { mesh, solid: bodies[0].solid }
}

/// Ten fixed places and turns, near and far from the origin.
pub fn places() -> Vec<Matrix> {
    let mut seed = 77_u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as f64 / f64::from(u32::MAX >> 1) * 2.0 - 1.0
    };
    (0..10)
        .map(|i| {
            let axis = v(next(), next(), next()).unit().unwrap();
            let angle = 3.1 * next();
            let (s, c) = angle.sin_cos();
            let turn = |p: Vec3| p * c + axis.cross(p) * s + axis * (axis.dot(p) * (1.0 - c));
            let far = if i % 3 == 0 { 2000.0 } else { 30.0 };
            let origin = v(next(), next(), next()) * far;
            Matrix { x: turn(Vec3::X), y: turn(Vec3::Y), z: turn(Vec3::Z), origin }
        })
        .collect()
}
