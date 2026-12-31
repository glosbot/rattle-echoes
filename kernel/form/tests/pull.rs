// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moves of parts of a cage, against places worked out by hand.
#![allow(dead_code)]

use body::{Shapes, measure};
use form::{
    Cage, Faces, Falloff, Limits, along_normals, move_edges, move_faces, move_points, pull_soft, pull_surface,
    smooth_body,
};
use num::{Fault, Matrix, Result, Vec3};
use std::f64::consts::TAU;

/// A cube from -size to size.
fn cube(size: f64) -> Cage {
    let points = (0..8).map(|i| {
        let at = |bit: usize| if i >> bit & 1 == 1 { size } else { -size };
        Vec3::new(at(0), at(1), at(2))
    });
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    Cage::new(points.collect(), faces.iter().map(|f| f.to_vec()).collect()).unwrap()
}

/// A flat open sheet of n by n squares of the side `step` in z = 0, looking up, from (0, 0). Point (i, j) has the
/// number j (n + 1) + i.
fn sheet(n: u32, step: f64) -> Cage {
    let w = n + 1;
    let points = (0..w * w).map(|i| Vec3::new(f64::from(i % w) * step, f64::from(i / w) * step, 0.0));
    let faces = (0..n * n).map(|f| {
        let a = f / n * w + f % n;
        vec![a, a + 1, a + w + 1, a + w]
    });
    Cage::new(points.collect(), faces.collect()).unwrap()
}

/// A ring with 12 faces around its axis z and 8 around its tube, radii 20 and 5. Point (u, v) has the number 8 u + v.
fn ring() -> Cage {
    let points = (0..96).map(|i| {
        let (u, v) = (f64::from(i / 8) * TAU / 12.0, f64::from(i % 8) * TAU / 8.0);
        let r = 20.0 + 5.0 * v.cos();
        Vec3::new(r * u.cos(), r * u.sin(), 5.0 * v.sin())
    });
    let faces = (0..96u32).map(|i| {
        let (u, v) = (i / 8, i % 8);
        let at = |u: u32, v: u32| (u % 12) * 8 + v % 8;
        vec![at(u, v), at(u + 1, v), at(u + 1, v + 1), at(u, v + 1)]
    });
    Cage::new(points.collect(), faces.collect()).unwrap()
}

/// Points - edges + faces.
fn euler(cage: &Cage) -> i64 {
    cage.points.len() as i64 - cage.edges().len() as i64 + cage.faces.len() as i64
}

/// The volume inside the flat triangles of the faces, fanned from their first corner.
fn volume(cage: &Cage) -> f64 {
    let p = |i: u32| cage.points[i as usize] - cage.points[0];
    let six: f64 = cage.faces.iter().flat_map(|f| (2..f.len()).map(|i| p(f[0]).dot(p(f[i - 1]).cross(p(f[i]))))).sum();
    six / 6.0
}

fn near(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-8
}

fn shift(x: f64, y: f64, z: f64) -> Matrix {
    Matrix { origin: Vec3::new(x, y, z), ..Matrix::IDENTITY }
}

fn refused<T: std::fmt::Debug>(result: Result<T>) {
    let error = result.unwrap_err();
    assert_eq!(error.fault, Fault::Refused, "{error}");
}

#[test]
fn points_edges_and_faces_move_each_point_once() {
    let mut start = cube(10.0);
    start.creases.insert([4, 5], f64::INFINITY);
    start.corners.insert(7, 2.0);
    let up = shift(0.0, 0.0, 3.0);
    let top = [4, 5, 6, 7];
    let by_points = move_points(&start, &[4, 4, 5, 6, 7], &up).unwrap();
    // Edges and faces that share points move them once
    let by_edges = move_edges(&start, &[[4, 5], [7, 5], [7, 6], [6, 4]], &up).unwrap();
    let by_face = move_faces(&start, &[1, 1], &up).unwrap();
    for result in [&by_points, &by_edges, &by_face] {
        for i in 0..8 {
            let want = start.points[i] + if top.contains(&i) { Vec3::Z * 3.0 } else { Vec3::ZERO };
            assert!(near(result.points[i], want));
        }
        assert_eq!(result.faces, start.faces);
        assert_eq!(result.creases, start.creases);
        assert_eq!(result.corners, start.corners);
        assert!((volume(result) - 20.0 * 20.0 * 23.0).abs() < 1e-8);
        assert!(result.is_closed() && euler(result) == 2);
    }
}

#[test]
fn a_mirror_turns_only_whole_pieces() {
    let flip = Matrix { x: -Vec3::X, ..Matrix::IDENTITY };
    let two = Cage::together(&[cube(1.0), cube(2.0).moved(&shift(10.0, 0.0, 0.0))]);
    let all: Vec<u32> = (0..8).collect();
    let result = move_points(&two, &all, &flip).unwrap();
    assert_eq!(result.points[1], Vec3::new(-1.0, -1.0, -1.0));
    assert!((volume(&result) - (8.0 + 64.0)).abs() < 1e-9);
    assert_eq!(result.faces[6..], two.faces[6..]);
}

#[test]
fn a_soft_pull_falls_off_with_the_distance() {
    let start = sheet(4, 10.0);
    let up = shift(0.0, 0.0, 10.0);
    // Point 12 is in the middle, 13 is 10 mm from it, 14 is 20 mm, 18 is 14.14 mm
    let t = |d: f64| d / 25.0;
    let falls: [(Falloff, fn(f64) -> f64); 3] = [
        (Falloff::Linear, |t| 1.0 - t),
        (Falloff::Smooth, |t| 1.0 - 3.0 * t * t + 2.0 * t * t * t),
        (Falloff::Round, |t| (1.0 - t * t).sqrt()),
    ];
    for (falloff, weight) in falls {
        let result = pull_soft(&start, &[12], &up, 25.0, falloff).unwrap();
        assert!(near(result.points[12], Vec3::new(20.0, 20.0, 10.0)));
        assert!((result.points[13].z - 10.0 * weight(t(10.0))).abs() < 1e-12);
        assert!((result.points[14].z - 10.0 * weight(t(20.0))).abs() < 1e-12);
        assert!((result.points[18].z - 10.0 * weight(t(200f64.sqrt()))).abs() < 1e-12);
        // 28.28 mm away
        assert_eq!(result.points[24], start.points[24]);
    }
    // Nearest of two chosen points
    let two = pull_soft(&start, &[10, 14], &up, 15.0, Falloff::Linear).unwrap();
    assert!((two.points[11].z - 10.0 / 3.0).abs() < 1e-12);
    assert!((two.points[13].z - 10.0 / 3.0).abs() < 1e-12);
    assert_eq!(two.points[12], start.points[12]);
    assert_eq!(pull_soft(&start, &[12], &up, 1e-9, Falloff::Round).unwrap().points[13], start.points[13]);
    for reach in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        refused(pull_soft(&start, &[12], &up, reach, Falloff::Linear));
    }
}

#[test]
fn along_the_normals() {
    let diagonal = Vec3::new(1.0, 1.0, 1.0) / 3f64.sqrt();
    let smooth = cube(10.0);
    let mut sharp = smooth.clone();
    sharp.edges().iter().for_each(|e| {
        sharp.creases.insert(*e, f64::INFINITY);
    });
    for cage in [&smooth, &sharp] {
        let result = along_normals(cage, &[7], 2.0).unwrap();
        assert!(near(result.points[7], cage.points[7] + diagonal * 2.0));
        assert_eq!(result.points[0], cage.points[0]);
    }
    let in_all = along_normals(&ring(), &[0, 4], 1.5).unwrap();
    assert!(near(in_all.points[0], Vec3::new(26.5, 0.0, 0.0)));
    assert!(near(in_all.points[4], Vec3::new(13.5, 0.0, 0.0)));
    let flat = along_normals(&sheet(2, 5.0), &[0, 4], -1.0).unwrap();
    assert!(near(flat.points[4], Vec3::new(5.0, 5.0, -1.0)));
    assert!(near(flat.points[0], Vec3::new(0.0, 0.0, -1.0)));
    refused(along_normals(&smooth, &[0], 0.0));
    refused(along_normals(&smooth, &[0], f64::NAN));
}

#[test]
fn the_surface_is_pulled_to_places() {
    let start = cube(10.0);
    let to = start.on_surface().unwrap()[7] + Vec3::new(1.0, 2.0, 3.0);
    let result = pull_surface(&start, &[(7, to)]).unwrap();
    assert!(near(result.on_surface().unwrap()[7], to));
    assert_eq!(result.points[..7], start.points[..7]);
    let mut shapes = Shapes::default();
    let (body, _) = smooth_body(&mut shapes, &result, Faces::Large, &Limits::default()).unwrap();
    assert!(measure(&shapes, &body).unwrap().volume > 0.0);
    // The surface of a scaled cage is the scaled surface: all points pulled there give the scaled cage
    let ring = ring();
    let grown = ring.moved(&Matrix { x: Vec3::X * 1.1, y: Vec3::Y * 1.1, z: Vec3::Z * 1.1, origin: Vec3::ZERO });
    let targets: Vec<(u32, Vec3)> =
        grown.on_surface().unwrap().into_iter().enumerate().map(|(i, p)| (i as u32, p)).collect();
    let result = pull_surface(&ring, &targets).unwrap();
    assert!(result.points.iter().zip(&grown.points).all(|(a, b)| (*a - *b).length() < 1e-6));
    // A sharp corner of a sheet lies on the surface, far from the origin too
    let mut far = sheet(3, 1.0).moved(&shift(1e5, -1e5, 1e5));
    far.corners.insert(0, f64::INFINITY);
    let to = far.points[0] + Vec3::new(0.0, 0.0, 0.5);
    let pulled = pull_surface(&far, &[(0, to)]).unwrap();
    assert!(near(pulled.points[0], to));
    refused(pull_surface(&start, &[]));
    refused(pull_surface(&start, &[(8, to)]));
    refused(pull_surface(&start, &[(1, to), (1, to)]));
    refused(pull_surface(&start, &[(1, Vec3::new(f64::NAN, 0.0, 0.0))]));
}

#[test]
fn wrong_input_is_refused() {
    let start = cube(10.0);
    let bad = Matrix { x: Vec3::new(f64::INFINITY, 0.0, 0.0), ..Matrix::IDENTITY };
    refused(move_points(&start, &[], &Matrix::IDENTITY));
    refused(move_points(&start, &[8], &Matrix::IDENTITY));
    refused(move_points(&start, &[0], &bad));
    refused(move_faces(&start, &[], &Matrix::IDENTITY));
    refused(move_faces(&start, &[6], &Matrix::IDENTITY));
    refused(move_edges(&start, &[], &Matrix::IDENTITY));
    refused(move_edges(&start, &[[0, 7]], &Matrix::IDENTITY));
    refused(move_points(&Cage::default(), &[0], &Matrix::IDENTITY));
}

#[test]
fn a_rim_point_goes_along_the_normal_of_the_surface() {
    // A sheet bent like a roof over x = 10: at the rim point (10, 0) the surface is level across the ridge
    let mut start = sheet(2, 10.0);
    for i in [1, 4, 7] {
        start.points[i].z = 6.0;
    }
    let normal = start.normals_on_surface().unwrap()[1].unwrap();
    assert!((normal - Vec3::Z).length() < 1e-12);
    let moved = along_normals(&start, &[1], 2.0).unwrap();
    assert!((moved.points[1] - Vec3::new(10.0, 0.0, 8.0)).length() < 1e-12);
}
