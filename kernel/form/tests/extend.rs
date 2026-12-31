// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Extrusions, against counts and volumes worked out by hand.
#![allow(dead_code)]

use form::{Cage, Creased, Way, extrude_each, extrude_edges, extrude_faces};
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

const PLAIN: Creased = Creased { foot: false, rim: false };
const UP: Way = Way::Along(Vec3::new(0.0, 0.0, 5.0));

#[test]
fn a_face_of_a_cube_grows_a_tube() {
    for steps in [1, 3] {
        let result = extrude_faces(&cube(10.0), &[1], UP, steps, PLAIN).unwrap();
        let cage = &result.cage;
        assert_eq!(result.faces, [1]);
        assert_eq!(cage.points.len(), 8 + 4 * steps as usize);
        assert_eq!(cage.faces.len(), 6 + 4 * steps as usize);
        assert!((volume(cage) - (8000.0 + 400.0 * 5.0)).abs() < 1e-8);
        assert!(cage.is_closed() && euler(cage) == 2);
        assert!(cage.faces[1].iter().all(|p| cage.points[*p as usize].z == 15.0));
    }
    let inward = extrude_faces(&cube(10.0), &[1], Way::Normal(-4.0), 1, PLAIN).unwrap().cage;
    assert!((volume(&inward) - (8000.0 - 400.0 * 4.0)).abs() < 1e-8);
}

#[test]
fn faces_that_share_an_edge_move_together() {
    // The top and the side towards x: their planes move by 2, the box becomes 22 by 20 by 22
    let result = extrude_faces(&cube(10.0), &[1, 5], Way::Normal(2.0), 1, PLAIN).unwrap().cage;
    assert!((volume(&result) - 22.0 * 22.0 * 20.0).abs() < 1e-8);
    assert_eq!(result.faces.len(), 6 + 6);
    assert!(result.is_closed() && euler(&result) == 2);
    assert!(result.points.iter().any(|p| near(*p, Vec3::new(12.0, 10.0, 12.0))));
    // Each for itself: two blocks of 20 by 20 by 2
    let each = extrude_each(&cube(10.0), &[1, 5], Way::Normal(2.0), 1, PLAIN).unwrap().cage;
    assert!((volume(&each) - (8000.0 + 2.0 * 800.0)).abs() < 1e-8);
    assert_eq!(each.faces.len(), 6 + 8);
    assert!(each.is_closed() && euler(&each) == 2);
    let all: Vec<u32> = (0..6).collect();
    let star = extrude_each(&cube(10.0), &all, Way::Normal(3.0), 2, PLAIN).unwrap().cage;
    assert!((volume(&star) - (8000.0 + 6.0 * 1200.0)).abs() < 1e-8);
    assert!(star.is_closed() && euler(&star) == 2);
    refused(extrude_faces(&cube(10.0), &all, Way::Normal(1.0), 1, PLAIN));
}

#[test]
fn open_sheets_and_the_ring() {
    let start = sheet(3, 10.0);
    let middle = extrude_faces(&start, &[4], Way::Normal(5.0), 1, PLAIN).unwrap().cage;
    assert_eq!((middle.points.len(), middle.faces.len()), (20, 13));
    assert_eq!(euler(&middle), 1);
    assert_eq!(middle.rims(), start.rims());
    // The whole sheet: a tube from its rim, the inner points keep their numbers
    let all: Vec<u32> = (0..9).collect();
    let lifted = extrude_faces(&start, &all, UP, 1, PLAIN).unwrap().cage;
    assert_eq!((lifted.points.len(), lifted.faces.len()), (16 + 12, 9 + 12));
    assert_eq!(lifted.points[5], Vec3::new(10.0, 10.0, 5.0));
    assert_eq!(lifted.points[0], Vec3::ZERO);
    assert_eq!(euler(&lifted), 1);
    // Two faces that meet in one point only
    let corner = extrude_faces(&start, &[0, 4], UP, 1, PLAIN).unwrap().cage;
    assert_eq!((corner.points.len(), corner.faces.len()), (24, 17));
    assert_eq!(euler(&corner), 1);
    // A whole band around the ring has two borders of 12 points
    let band: Vec<u32> = (0..12).map(|u| 8 * u).collect();
    let grown = extrude_faces(&ring(), &band, Way::Normal(1.0), 2, PLAIN).unwrap().cage;
    assert_eq!((grown.points.len(), grown.faces.len()), (96 + 48, 96 + 48));
    assert!(grown.is_closed() && euler(&grown) == 0);
    assert!(volume(&grown) > volume(&ring()));
}

#[test]
fn sharp_edges_stay_at_the_foot() {
    let mut start = cube(10.0);
    start.edges().iter().for_each(|e| {
        start.creases.insert(*e, f64::INFINITY);
    });
    start.corners.insert(4, 1.0);
    let plain = extrude_faces(&start, &[1], UP, 1, PLAIN).unwrap().cage;
    assert_eq!(plain.creases, start.creases);
    assert_eq!(plain.corners, start.corners);
    let both = extrude_faces(&start, &[1], UP, 1, Creased { foot: true, rim: true }).unwrap().cage;
    assert_eq!(both.creases.len(), 12 + 4);
    let top = |e: &[u32; 2]| e.iter().all(|p| both.points[*p as usize].z == 15.0);
    assert_eq!(both.creases.keys().filter(|e| top(e)).count(), 4);
    // A sharp edge inside the group moves with it
    let mut two = sheet(2, 10.0);
    two.creases.insert([1, 4], 2.0);
    let lifted = extrude_faces(&two, &[0, 1], UP, 1, PLAIN).unwrap().cage;
    assert_eq!(lifted.creases.len(), 1);
    let (e, s) = lifted.creases.iter().next().unwrap();
    assert_eq!(*s, 2.0);
    assert!(e.iter().all(|p| lifted.points[*p as usize].z == 5.0));
}

#[test]
fn edges_of_a_rim_grow() {
    let one = sheet(1, 10.0);
    let strip = extrude_edges(&one, &[[1, 0]], Vec3::new(0.0, -6.0, 0.0), 3, PLAIN).unwrap();
    assert_eq!((strip.cage.points.len(), strip.cage.faces.len()), (4 + 6, 1 + 3));
    assert_eq!(strip.faces, [1, 2, 3]);
    assert_eq!(strip.edges, [[6, 9]]);
    assert!(strip.edges[0].iter().all(|p| strip.cage.points[*p as usize].y == -6.0));
    assert_eq!(euler(&strip.cage), 1);
    // The new faces look the same way as the old one
    assert!((0..4).all(|f| near(strip.cage.normal(f).unwrap(), Vec3::Z)));
    let rim = [[0, 1], [1, 3], [3, 2], [2, 0]];
    let tray = extrude_edges(&one, &rim, Vec3::Z * 4.0, 1, Creased { foot: true, rim: true }).unwrap();
    assert_eq!((tray.cage.points.len(), tray.cage.faces.len(), tray.edges.len()), (8, 5, 4));
    assert_eq!(euler(&tray.cage), 1);
    assert_eq!(tray.cage.rims().len(), 1);
    assert!(tray.cage.rims()[0].iter().all(|p| tray.cage.points[*p as usize].z == 4.0));
    assert_eq!(tray.cage.creases.len(), 8);
    let again = extrude_edges(&tray.cage, &tray.edges, Vec3::Z * 4.0, 1, PLAIN).unwrap();
    assert_eq!(again.cage.faces.len(), 9);
}

#[test]
fn wrong_input_is_refused() {
    let start = cube(10.0);
    let open = sheet(2, 1.0);
    refused(extrude_faces(&start, &[], UP, 1, PLAIN));
    refused(extrude_faces(&start, &[6], UP, 1, PLAIN));
    refused(extrude_faces(&start, &[1], UP, 0, PLAIN));
    refused(extrude_faces(&start, &[1], Way::Normal(0.0), 1, PLAIN));
    refused(extrude_faces(&start, &[1], Way::Along(Vec3::ZERO), 1, PLAIN));
    refused(extrude_each(&start, &[1], Way::Normal(f64::NAN), 1, PLAIN));
    assert_eq!(extrude_faces(&start, &[1], UP, 2000, PLAIN).unwrap_err().fault, Fault::Limit);
    refused(extrude_edges(&start, &[[0, 1]], Vec3::Z, 1, PLAIN));
    refused(extrude_edges(&open, &[[1, 4]], Vec3::Z, 1, PLAIN));
    refused(extrude_edges(&open, &[[0, 8]], Vec3::Z, 1, PLAIN));
    refused(extrude_edges(&open, &[], Vec3::Z, 1, PLAIN));
    refused(extrude_edges(&open, &[[0, 1]], Vec3::ZERO, 1, PLAIN));
}
