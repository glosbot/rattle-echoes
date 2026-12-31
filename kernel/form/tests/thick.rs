// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Thickened cages and offset surfaces, against volumes and places worked out by hand.
#![allow(dead_code)]

use body::{Shapes, measure};
use form::{Cage, Faces, Limits, Wall, smooth_body, surface_offset, thicken};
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
fn a_sheet_becomes_a_plate() {
    let start = sheet(3, 10.0);
    for distance in [2.0, -2.0] {
        for wall in [Wall::Smooth, Wall::Sharp] {
            let result = thicken(&start, distance, wall).unwrap();
            let cage = &result.cage;
            assert!(cage.is_closed() && euler(cage) == 2);
            assert!((volume(cage) - 900.0 * 2.0).abs() < 1e-9);
            assert_eq!((result.layer.len(), result.wall.len()), (9, 12));
            assert!((0..16).all(|i| near(cage.points[16 + i], start.points[i] + Vec3::Z * distance)));
            assert_eq!(cage.points[..16], start.points[..]);
            assert_eq!(cage.creases.len(), if wall == Wall::Sharp { 24 } else { 0 });
        }
    }
    let two = thicken(&start, 1.0, Wall::Open).unwrap();
    assert!(!two.cage.is_closed() && two.wall.is_empty());
    assert_eq!((two.cage.rims().len(), euler(&two.cage)), (2, 2));
}

#[test]
fn a_box_without_top_keeps_its_walls() {
    let mut open = cube(10.0);
    open.faces.remove(1);
    let result = thicken(&open, -1.0, Wall::Sharp).unwrap().cage;
    // Outside 20 by 20 by 20, the hollow 18 by 18 by 19
    assert!((volume(&result) - (8000.0 - 18.0 * 18.0 * 19.0)).abs() < 1e-8);
    assert!(result.is_closed() && euler(&result) == 2);
}

#[test]
fn a_closed_cage_becomes_hollow() {
    let start = cube(10.0);
    let out = thicken(&start, 1.0, Wall::Smooth).unwrap();
    assert!(out.wall.is_empty());
    assert!((volume(&out.cage) - (22f64.powi(3) - 8000.0)).abs() < 1e-8);
    assert!(out.cage.is_closed() && euler(&out.cage) == 4);
    let within = thicken(&start, -1.0, Wall::Open).unwrap().cage;
    assert!((volume(&within) - (8000.0 - 18f64.powi(3))).abs() < 1e-8);
    // The smooth surface of a larger cube is the same surface, larger
    let limits = Limits::default();
    let mut shapes = Shapes::default();
    let (solid, _) = smooth_body(&mut shapes, &start, Faces::Large, &limits).unwrap();
    let whole = measure(&shapes, &solid).unwrap().volume;
    let (hollow, _) = smooth_body(&mut shapes, &out.cage, Faces::Large, &limits).unwrap();
    let wall = measure(&shapes, &hollow).unwrap().volume;
    assert!((wall / whole - (1.1f64.powi(3) - 1.0)).abs() < 1e-3, "{wall} {whole}");
}

#[test]
fn the_ring_and_creases() {
    let result = thicken(&ring(), 1.0, Wall::Smooth).unwrap().cage;
    assert!(result.is_closed() && euler(&result) == 0);
    let outer = result.points[96];
    assert!(outer.y.abs() < 1e-9 && outer.z.abs() < 1e-9);
    // The four planes beside it are turned by 15 degrees around the axis; around the tube they lean by the angle of the
    // chord, whose ends are 5 (1 - cos 45°) cos 15° apart outwards and 5 sin 45° upwards
    let half = 15f64.to_radians().cos();
    let lean = (5.0 * (1.0 - (TAU / 8.0).cos()) * half).atan2(5.0 * (TAU / 8.0).sin());
    assert!((outer.x - 25.0 - 1.0 / (lean.cos() * half)).abs() < 1e-9, "{}", outer.x);
    let mut sharp = sheet(2, 4.0).moved(&shift(1e6, 1e6, 0.0));
    sharp.creases.insert([1, 4], 3.0);
    sharp.corners.insert(4, f64::INFINITY);
    let thick = thicken(&sharp, 0.001, Wall::Smooth).unwrap().cage;
    assert_eq!(thick.creases[&[10, 13]], 3.0);
    assert_eq!(thick.corners[&13], f64::INFINITY);
    assert!(near(thick.points[13], sharp.points[4] + Vec3::Z * 0.001));
}

#[test]
fn the_surface_is_offset() {
    let mut sharp = cube(10.0);
    sharp.edges().iter().for_each(|e| {
        sharp.creases.insert(*e, f64::INFINITY);
    });
    let grown = surface_offset(&sharp, 1.0).unwrap();
    assert!(grown.points.iter().zip(&sharp.points).all(|(a, b)| near(*a, *b * 1.1)));
    assert_eq!(grown.creases, sharp.creases);
    // A smooth cube: its corners lie on the diagonals, so the new cage is a cube again
    let round = cube(10.0);
    let corner = round.on_surface().unwrap()[7];
    let factor = 1.0 + 1.0 / corner.length();
    let grown = surface_offset(&round, 1.0).unwrap();
    assert!(grown.points.iter().zip(&round.points).all(|(a, b)| near(*a, *b * factor)));
    let flat = surface_offset(&sheet(3, 5.0), -2.0).unwrap();
    assert!(flat.points.iter().zip(&sheet(3, 5.0).points).all(|(a, b)| near(*a, *b - Vec3::Z * 2.0)));
    let start = ring();
    let result = surface_offset(&start, 0.5).unwrap();
    let (was, is) = (start.on_surface().unwrap(), result.on_surface().unwrap());
    let normals = start.normals_on_surface().unwrap();
    for i in 0..96 {
        assert!((is[i] - was[i] - normals[i].unwrap() * 0.5).length() < 1e-6);
    }
}

#[test]
fn wrong_input_is_refused() {
    let start = cube(10.0);
    for distance in [0.0, f64::NAN, f64::INFINITY, -10.0, -12.0] {
        refused(thicken(&start, distance, Wall::Smooth));
        refused(surface_offset(&start, distance * 2.0));
    }
    // Deeper than the tube of the ring is thick
    refused(thicken(&ring(), -6.0, Wall::Smooth));
    let line = Cage { points: vec![Vec3::ZERO, Vec3::X, Vec3::X * 2.0], faces: vec![vec![0, 1, 2]], ..Cage::default() };
    refused(thicken(&line, 1.0, Wall::Smooth));
    refused(thicken(&Cage::default(), 1.0, Wall::Smooth));
}

#[test]
fn thickened_sheets_are_solids() {
    for wall in [Wall::Smooth, Wall::Sharp] {
        let cage = thicken(&sheet(3, 10.0), 4.0, wall).unwrap().cage;
        let mut shapes = Shapes::default();
        let (solid, _) = smooth_body(&mut shapes, &cage, Faces::Large, &Limits::default()).unwrap();
        let volume = measure(&shapes, &solid).unwrap().volume;
        // Round in plan at the corners, so less than the flat plate of 3600
        assert!(volume > 2000.0 && volume < 3600.0, "{volume}");
    }
}

#[test]
fn a_layer_that_goes_through_the_other_is_refused() {
    // A point that stays sharp between smooth edges is a needle, thinner than any wall,
    // unless both layers lead the same way, as in an even cube
    let mut cage = cube(10.0);
    cage.corners.insert(3, f64::INFINITY);
    assert!(thicken(&cage, -2.5, Wall::Smooth).is_ok());
    cage.points.iter_mut().for_each(|p| *p = Vec3::new(1.5 * p.x, p.y, 0.7 * p.z));
    cage.creases.insert([0, 1], 1.5);
    [[4, 5], [5, 7], [6, 7], [4, 6]].map(|edge| cage.creases.insert(edge, f64::INFINITY));
    let error = thicken(&cage, -2.5, Wall::Smooth).unwrap_err();
    assert!(error.fault == Fault::Refused && error.text.contains("goes through itself"), "{}", error.text);
    // A thin wavy skin beside its own second layer does not count as a crossing
    let mut wave = sheet(4, 10.0);
    wave.points.iter_mut().for_each(|p| p.z = 5.0 * (0.13 * p.x).sin() * (0.09 * p.y).cos());
    assert!(thicken(&wave, 0.003, Wall::Sharp).is_ok());
}
