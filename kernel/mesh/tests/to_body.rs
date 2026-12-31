// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies from meshes.

mod common;

use body::{Mesh, Shapes, examine};
use common::{ball, cuboid, heap, turned, volume};
use mesh::to_body::flat;
use mesh::unclean::{Inside, cut, join};

fn near(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within, "{a} is not {b}");
}

/// Faces, edges, corners, volume and area.
fn flat_of(mesh: &Mesh, within: f64) -> ([usize; 3], f64, f64) {
    let mut shapes = Shapes::default();
    let body = flat(&mut shapes, mesh, within).unwrap();
    assert!(body.solid);
    let (parts, size) = examine(&shapes, &body).unwrap();
    let size = size.unwrap();
    ([parts.faces.len(), parts.edges.len(), parts.corners.len()], size.volume, size.area)
}

#[test]
fn a_box_has_six_faces() {
    let (counts, volume, area) = flat_of(&cuboid([0.0; 3], [2.0, 3.0, 4.0]), 1e-6);
    assert_eq!(counts, [6, 12, 8]);
    near(volume, 24.0, 1e-12);
    near(area, 52.0, 1e-12);
}

#[test]
fn many_triangles_in_a_plane_are_one_face() {
    // Grooves leave many points and triangles on the sides that stay whole
    let block = cuboid([0.0; 3], [30.0, 10.0, 5.0]);
    let tools: Vec<Mesh> =
        (0..7).map(|i| f64::from(i) * 4.0 + 1.0).map(|x| cuboid([x, 2.0, 3.0], [x + 2.0, 8.0, 6.0])).collect();
    let made = cut(&block, &tools.iter().collect::<Vec<_>>(), Inside::Positive).unwrap();
    let (counts, volume, _) = flat_of(&turned(&made, 0.4, 0.5, 0.6), 1e-6);
    assert_eq!(counts, [6 + 7 * 5, 12 + 7 * 12, 8 + 7 * 8]);
    near(volume, 1500.0 - 7.0 * 24.0, 1e-8);
}

#[test]
fn numbers_of_24_bits_become_decimal() {
    let mut mesh = cuboid([0.1, 0.2, 0.3], [10.1, 20.2, 30.3]);
    for p in &mut mesh.points {
        (p.x, p.y, p.z) = (f64::from(p.x as f32), f64::from(p.y as f32), f64::from(p.z as f32));
    }
    let (_, volume, _) = flat_of(&mesh, 1e-6);
    near(volume, 10.0 * 20.0 * 30.0, 1e-9);
}

#[test]
fn a_ball_of_facets_keeps_them() {
    let ball = ball(num::Vec3::ZERO, 10.0, 12);
    let (counts, size, _) = flat_of(&ball, 1e-6);
    // Between two circles two triangles are one flat side; at the poles they are alone
    assert_eq!(counts[0], 24 * 12);
    near(size, volume(&ball), 1e-9);
}

#[test]
fn two_blocks_side_by_side_share_a_plane() {
    let one = cuboid([0.0; 3], [2.0, 2.0, 2.0]);
    let two = cuboid([2.0, 0.0, 0.0], [5.0, 2.0, 1.0]);
    let made = join(&[&heap(&[one, two])], Inside::Positive).unwrap();
    let (counts, volume, _) = flat_of(&made, 1e-6);
    assert_eq!(counts, [8, 18, 12]);
    near(volume, 14.0, 1e-12);
}

#[test]
fn an_open_mesh_is_a_surface_body() {
    let mut mesh = cuboid([0.0; 3], [1.0; 3]);
    mesh.triangles.truncate(8);
    mesh.surfaces.truncate(8);
    let mut shapes = Shapes::default();
    let body = flat(&mut shapes, &mesh, 1e-6).unwrap();
    assert!(!body.solid);
    assert_eq!(body::topology(&shapes, &body).unwrap().faces.len(), 4);
}

#[test]
fn what_does_not_fit_together_is_refused() {
    let cube = cuboid([0.0; 3], [1.0; 3]);
    let twice = heap(&[cube.clone(), cube.clone()]);
    let mut same = twice.clone();
    same.triangles.iter_mut().flatten().for_each(|p| *p %= 8);
    for mesh in [&same, &Mesh::default()] {
        assert!(matches!(flat(&mut Shapes::default(), mesh, 1e-6).unwrap_err().fault, num::Fault::Refused));
    }
    assert!(flat(&mut Shapes::default(), &cube, f64::NAN).is_err());
}

#[test]
fn a_free_border_with_many_corners_is_no_circle() {
    // A ring between two polygons with 48 corners each, all in one plane
    let corner = |radius: f64, i: u32| {
        let (sin, cos) = (std::f64::consts::TAU * f64::from(i % 48) / 48.0).sin_cos();
        num::Vec3::new(radius * cos, radius * sin, 3.0)
    };
    let mut ring = Mesh::default();
    for i in 0..48 {
        ring.points.extend([corner(21.0, i), corner(15.0, i)]);
        let (a, b) = (2 * i, 2 * ((i + 1) % 48));
        ring.triangles.extend([[a, b, b + 1], [a, b + 1, a + 1]]);
        ring.surfaces.extend([0, 0]);
    }
    let mut shapes = Shapes::default();
    let body = flat(&mut shapes, &ring, 1e-6).unwrap();
    let (parts, size) = examine(&shapes, &body).unwrap();
    assert_eq!([parts.faces.len(), parts.edges.len(), parts.corners.len()], [1, 96, 96]);
    near(size.unwrap().area, 24.0 * (std::f64::consts::TAU / 48.0).sin() * (21.0 * 21.0 - 15.0 * 15.0), 1e-9);
}

#[test]
fn points_along_a_straight_free_border_are_no_corners() {
    let mut plate = Mesh::default();
    for i in 0..5 {
        plate.points.extend([0.0, 7.0].map(|y| num::Vec3::new(f64::from(i) * 2.5, y, 0.0)));
    }
    for i in 0..4 {
        plate.triangles.extend([[2 * i, 2 * i + 2, 2 * i + 3], [2 * i, 2 * i + 3, 2 * i + 1]]);
        plate.surfaces.extend([0, 0]);
    }
    let mut shapes = Shapes::default();
    let body = flat(&mut shapes, &plate, 1e-6).unwrap();
    let (parts, size) = examine(&shapes, &body).unwrap();
    assert_eq!([parts.faces.len(), parts.edges.len(), parts.corners.len()], [1, 4, 4]);
    near(size.unwrap().area, 70.0, 1e-12);
}
