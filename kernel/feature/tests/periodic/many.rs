// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies with one plane for each triangle, as a lattice has them.

use body::{Body, Mesh, Shapes, measure};
use feature::moved;
use geom::{Frame, Surface};
use num::{Matrix, Vec3};
use std::time::Instant;

/// A block of 100 x 100 mm with a wavy top of `n` x `n` places and one plane for each triangle.
fn wavy(shapes: &mut Shapes, n: u32) -> Body {
    let top = |i: u32, j: u32| {
        let (x, y) = (100.0 * f64::from(i) / f64::from(n), 100.0 * f64::from(j) / f64::from(n));
        Vec3::new(x, y, 10.0 + (x * 0.31).sin() * (y * 0.23).cos() + 0.001 * x)
    };
    let mut mesh = Mesh::default();
    for level in 0..2 {
        mesh.points.extend((0..=n).flat_map(|i| (0..=n).map(move |j| (i, j))).map(|(i, j)| {
            let p = top(i, j);
            if level == 0 { p } else { Vec3::new(p.x, p.y, 0.0) }
        }));
    }
    let at = |i: u32, j: u32, level: u32| (level * (n + 1) + i) * (n + 1) + j;
    for i in 0..n {
        for j in 0..n {
            for level in 0..2 {
                let [a, b, c, d] = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| at(i, j, level));
                mesh.triangles.extend(if level == 0 { [[a, b, c], [a, c, d]] } else { [[a, c, b], [a, d, c]] });
            }
        }
        for (a, b) in [((i, 0), (i + 1, 0)), ((n, i), (n, i + 1)), ((i + 1, n), (i, n)), ((0, i + 1), (0, i))] {
            let ([a, b], [c, d]) = ([a, b].map(|(i, j)| at(i, j, 1)), [b, a].map(|(i, j)| at(i, j, 0)));
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    let plane = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|corner| mesh.points[corner as usize]);
        Surface::Plane { frame: Frame::around(a, (b - a).cross(c - a)).unwrap() }
    };
    let first = shapes.surfaces.len() as u32;
    let planes: Vec<Surface> = mesh.triangles.iter().map(plane).collect();
    mesh.surfaces = (first..first + planes.len() as u32).collect();
    shapes.surfaces.extend(planes);
    mesh.check().unwrap();
    Body { mesh, solid: true }
}

/// With a table that is searched from its beginning for each surface this did not end within minutes.
#[test]
fn a_body_with_a_plane_for_each_triangle_moves_at_once() {
    let mut shapes = Shapes::default();
    let body = wavy(&mut shapes, 160);
    assert!(body.mesh.triangles.len() > 100_000);
    let start = Instant::now();
    let there = moved(&mut shapes, &body, &Matrix { origin: Vec3::new(1.0, 2.0, 3.0), ..Matrix::IDENTITY }).unwrap();
    let time = start.elapsed();
    println!("{} triangles moved: {time:?}", body.mesh.triangles.len());
    assert!(time.as_secs() < 20, "{time:?}");
    for (surface, corners) in there.mesh.surfaces.iter().zip(&there.mesh.triangles) {
        let Surface::Plane { frame } = &shapes.surfaces[*surface as usize] else { panic!("no plane") };
        assert!(corners.iter().all(|&i| (there.mesh.points[i as usize] - frame.origin).dot(frame.z).abs() < 1e-9));
    }
    let small = wavy(&mut shapes, 20);
    let there = moved(&mut shapes, &small, &Matrix { origin: Vec3::X, ..Matrix::IDENTITY }).unwrap();
    let [before, after] = [&small, &there].map(|body| measure(&shapes, body).unwrap());
    assert!((before.volume - after.volume).abs() < 1e-9 * before.volume);
    assert!((after.centre - before.centre - Vec3::X).length() < 1e-9);
}
