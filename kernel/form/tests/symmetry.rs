// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Mirrored and turned cages, against counts and volumes worked out by hand.
#![allow(dead_code)]

use form::{Cage, Symmetry, mirrored_half, symmetric, turned_copies};
use geom::Frame;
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

fn plane(origin: Vec3, z: Vec3) -> Frame {
    Frame::around(origin, z).unwrap()
}

#[test]
fn a_cut_cube_is_mirrored() {
    let result = mirrored_half(&cube(10.0), &Frame::WORLD).unwrap();
    assert_eq!((result.points.len(), result.faces.len()), (12, 10));
    assert!((volume(&result) - 8000.0).abs() < 1e-8);
    assert!(result.is_closed() && euler(&result) == 2);
    // Cut above the middle: twice the 5 mm that are left
    let thin = mirrored_half(&cube(10.0), &plane(Vec3::Z * 5.0, Vec3::Z)).unwrap();
    assert!((volume(&thin) - 400.0 * 10.0).abs() < 1e-8);
    // A face in the plane falls out
    let resting = cube(10.0).moved(&shift(0.0, 0.0, 10.0));
    let tall = mirrored_half(&resting, &Frame::WORLD).unwrap();
    assert_eq!((tall.points.len(), tall.faces.len()), (12, 10));
    assert!((volume(&tall) - 16000.0).abs() < 1e-8);
    // Nearly in the plane counts as in it, far from the origin too
    let far = cube(10.0).moved(&shift(1e5, 0.0, 1e5 + 10.0 + 1e-7));
    let tall = mirrored_half(&far, &plane(Vec3::Z * 1e5, Vec3::Z)).unwrap();
    assert!((volume(&tall) - 16000.0).abs() < 1e-3);
    // Away from the plane: the cage and its image
    let two = mirrored_half(&cube(10.0), &plane(Vec3::Z * -30.0, Vec3::Z)).unwrap();
    assert_eq!((two.points.len(), euler(&two)), (16, 4));
    assert!((volume(&two) - 16000.0).abs() < 1e-7);
}

#[test]
fn creases_and_the_ring_under_a_mirror() {
    let mut sharp = cube(10.0);
    sharp.edges().iter().for_each(|e| {
        sharp.creases.insert(*e, f64::INFINITY);
    });
    let result = mirrored_half(&sharp, &Frame::WORLD).unwrap();
    // Top, bottom and the halves of the upright edges on both sides; the cut is smooth
    assert_eq!(result.creases.len(), 16);
    let mut held = cube(10.0);
    held.corners.insert(7, 2.0);
    assert_eq!(mirrored_half(&held, &Frame::WORLD).unwrap().corners.len(), 2);
    for normal in [Vec3::Z, Vec3::X, -Vec3::Y] {
        let whole = mirrored_half(&ring(), &plane(Vec3::ZERO, normal)).unwrap();
        assert_eq!((whole.points.len(), whole.faces.len()), (96, 96));
        assert!(whole.is_closed() && euler(&whole) == 0);
        assert!((volume(&whole) - volume(&ring())).abs() < 1e-7);
    }
    let strip = mirrored_half(&sheet(2, 5.0), &plane(Vec3::ZERO, Vec3::X)).unwrap();
    assert_eq!((strip.points.len(), strip.faces.len(), euler(&strip)), (15, 8, 1));
}

#[test]
fn a_mirror_that_cannot_be() {
    refused(mirrored_half(&cube(10.0), &plane(Vec3::Z * 11.0, Vec3::Z)));
    // All of the cube beside an edge in the plane: four faces would meet there
    refused(mirrored_half(&cube(10.0), &plane(Vec3::new(-10.0, -10.0, 0.0), Vec3::new(1.0, 1.0, 0.0))));
    let broken = Frame { z: Vec3::ZERO, ..Frame::WORLD };
    refused(mirrored_half(&cube(10.0), &broken));
    refused(mirrored_half(&Cage::default(), &Frame::WORLD));
}

/// A quarter of a flat box of 20 by 20 by 5.
fn quarter(angle: f64) -> Cage {
    let mut cage = cube(1.0).moved(&Matrix {
        x: Vec3::X * 5.0,
        y: Vec3::Y * 5.0,
        z: Vec3::Z * 2.5,
        origin: Vec3::new(5.0, 5.0, 2.5),
    });
    for i in [2, 6] {
        cage.points[i] = Vec3::new(10.0 * angle.cos(), 10.0 * angle.sin(), cage.points[i].z);
    }
    cage
}

#[test]
fn sectors_are_turned_into_a_whole() {
    let block = turned_copies(&quarter(TAU / 4.0), &Frame::WORLD, 4).unwrap();
    assert_eq!((block.points.len(), block.faces.len()), (18, 16));
    assert!(block.is_closed() && euler(&block) == 2);
    assert!((volume(&block) - 2000.0).abs() < 1e-8);
    // One slice of the ring, open on both sides
    let ring = ring();
    let mut slice = Cage { points: ring.points[..16].to_vec(), faces: ring.faces[..8].to_vec(), ..Cage::default() };
    slice.creases.insert([0, 8], 2.0);
    slice.corners.insert(2, 1.0);
    let whole = turned_copies(&slice, &Frame::WORLD, 12).unwrap();
    assert_eq!((whole.points.len(), whole.faces.len()), (96, 96));
    assert!(whole.is_closed() && euler(&whole) == 0);
    assert!((volume(&whole) - volume(&ring)).abs() < 1e-7);
    assert_eq!((whole.creases.len(), whole.corners.len()), (12, 12));
    // Half of a sheet around its corner becomes a sheet
    let cross = turned_copies(&sheet(2, 5.0), &Frame::WORLD, 4).unwrap();
    assert_eq!((cross.points.len(), cross.faces.len(), euler(&cross)), (25, 16, 1));
    let elsewhere = plane(Vec3::new(100.0, -50.0, 7.0), Vec3::Z);
    let moved = turned_copies(&sheet(2, 5.0).moved(&shift(100.0, -50.0, 7.0)), &elsewhere, 4).unwrap();
    assert_eq!(moved.points.len(), 25);
}

#[test]
fn sectors_that_do_not_fit() {
    refused(turned_copies(&quarter(TAU / 4.0), &Frame::WORLD, 1));
    assert_eq!(turned_copies(&quarter(TAU / 4.0), &Frame::WORLD, 2000).unwrap_err().fault, Fault::Limit);
    refused(turned_copies(&cube(1.0).moved(&shift(10.0, 0.0, 0.0)), &Frame::WORLD, 4));
    // A sheet of a sector of 89.999 degrees leaves a slit
    let mut narrow = sheet(2, 5.0);
    let turn = 0.001f64.to_radians();
    for i in [3, 6] {
        let y = narrow.points[i].y;
        narrow.points[i] = Vec3::new(y * turn.sin(), y * turn.cos(), 0.0);
    }
    refused(turned_copies(&narrow, &Frame::WORLD, 4));
}

#[test]
fn partners_move_with_each_other() {
    let start = cube(10.0);
    let side = plane(Vec3::ZERO, Vec3::X);
    let mirror = Symmetry::find(&start, &side, 1e-9).unwrap();
    assert_eq!(mirror.partners(1), [1, 0]);
    let moved = mirror.follow(&start, &[1], |p| p + Vec3::new(2.0, 1.0, 0.0)).unwrap();
    assert!(near(moved.points[1], Vec3::new(12.0, -9.0, -10.0)));
    assert!(near(moved.points[0], Vec3::new(-12.0, -9.0, -10.0)));
    assert_eq!(moved.points[2..], start.points[2..]);
    // Both chosen: the positive side counts
    let both = mirror.follow(&start, &[0, 1], |p| p + Vec3::X * 2.0).unwrap();
    assert!(near(both.points[1], Vec3::new(12.0, -10.0, -10.0)));
    assert!(near(both.points[0], Vec3::new(-12.0, -10.0, -10.0)));
    // A point on the plane stays on it
    let open = sheet(2, 10.0).moved(&shift(-10.0, -10.0, 0.0));
    let mirror = Symmetry::find(&open, &side, 1e-9).unwrap();
    let lifted = mirror.follow(&open, &[4], |p| p + Vec3::new(3.0, 1.0, 2.0)).unwrap();
    assert!(near(lifted.points[4], Vec3::new(0.0, 1.0, 2.0)));
    // A point on an axis stays on it; the others turn
    let four = Symmetry::find_turned(&open, &Frame::WORLD, 4, 1e-9).unwrap();
    let spun = four.follow(&open, &[4, 2], |p| p + Vec3::new(1.0, 2.0, 3.0)).unwrap();
    assert!(near(spun.points[4], Vec3::new(0.0, 0.0, 3.0)));
    assert!(near(spun.points[2], Vec3::new(11.0, -8.0, 3.0)));
    assert!(near(spun.points[8], Vec3::new(8.0, 11.0, 3.0)));
    assert!(near(spun.points[6], Vec3::new(-11.0, 8.0, 3.0)));
    let twelve = Symmetry::find_turned(&ring(), &Frame::WORLD, 12, 1e-9).unwrap();
    let grown = twelve.follow(&ring(), &[0], |p| p * 1.2).unwrap();
    assert!((0..12).all(|u| near(grown.points[8 * u], ring().points[8 * u] * 1.2)));
    assert!(grown.is_closed() && euler(&grown) == 0);
    refused(twelve.follow(&start, &[0], |p| p));
    refused(twelve.follow(&ring(), &[96], |p| p));
}

#[test]
fn a_cage_is_made_symmetric() {
    let side = plane(Vec3::ZERO, Vec3::X);
    let mut start = sheet(2, 10.0).moved(&shift(-10.0, 0.0, 0.0));
    start.points[2] = Vec3::new(10.2, 0.1, 0.3);
    start.points[4] = Vec3::new(0.05, 10.0, 0.0);
    start.creases.insert([1, 2], 2.0);
    start.creases.insert([0, 1], 3.0);
    start.corners.insert(2, 1.0);
    let result = symmetric(&start, &side, 0.5).unwrap();
    assert!(near(result.points[2], Vec3::new(10.2, 0.1, 0.3)));
    assert!(near(result.points[0], Vec3::new(-10.2, 0.1, 0.3)));
    assert!(near(result.points[4], Vec3::new(0.0, 10.0, 0.0)));
    assert_eq!((result.creases[&[1, 2]], result.creases[&[0, 1]]), (2.0, 2.0));
    assert_eq!((result.corners[&0], result.corners[&2]), (1.0, 1.0));
    assert_eq!(result.faces, start.faces);
    assert!(Symmetry::find(&result, &side, 1e-9).is_ok());
    // Too far off, or nothing to pair with
    refused(symmetric(&start, &side, 0.01));
    refused(Symmetry::find(&start, &side, -1.0));
    refused(Symmetry::find(&start, &side, 100.0));
    refused(Symmetry::find(&cube(1.0).moved(&shift(5.0, 0.0, 0.0)), &side, 1e-9));
    refused(Symmetry::find_turned(&cube(1.0), &Frame::WORLD, 3, 1e-9));
    refused(Symmetry::find_turned(&cube(1.0), &Frame::WORLD, 1, 1e-9));
}
