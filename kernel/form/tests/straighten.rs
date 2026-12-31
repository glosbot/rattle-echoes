// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Regular shapes, against places worked out by hand.
#![allow(dead_code)]

use form::{Cage, Onto, Straight, cylindrify, even_spacing, flatten, match_rim, round_loop, smoothen, straighten};
use geom::{Curve, Frame, Segment};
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

fn line(from: Vec3, to: Vec3) -> Segment {
    let d = to - from;
    Segment { curve: Curve::Line { origin: from, direction: d / d.length() }, start: 0.0, end: d.length() }
}

#[test]
fn flat() {
    let mut start = cube(10.0);
    // Two opposite corners of the top up, two down
    for (i, h) in [(4, 1.0), (5, -1.0), (7, 1.0), (6, -1.0)] {
        start.points[i].z += h;
    }
    start.creases.insert([4, 5], 2.0);
    let fit = flatten(&start, &[4, 5, 6, 7], Onto::Fit).unwrap();
    assert!((4..8).all(|i| near(fit.points[i], cube(10.0).points[i])));
    assert_eq!(fit.creases, start.creases);
    let frame = Frame { origin: Vec3::Z * 12.0, ..Frame::WORLD };
    let given = flatten(&start, &[4, 5], Onto::Plane(frame)).unwrap();
    assert!(near(given.points[5], Vec3::new(10.0, -10.0, 12.0)));
    assert_eq!(given.points[6], start.points[6]);
    let far = start.moved(&shift(1e6, 0.0, -1e6));
    let fit = flatten(&far, &[4, 5, 6, 7], Onto::Fit).unwrap();
    assert!((4..8).all(|i| (fit.points[i].z - (10.0 - 1e6)).abs() < 1e-6));
    refused(flatten(&sheet(3, 1.0), &[0, 1, 2], Onto::Fit));
    refused(flatten(&start, &[0, 1], Onto::Fit));
    refused(flatten(&cube(10.0), &[0, 1, 2, 3, 4, 5, 6, 7], Onto::Fit));
}

#[test]
fn straight() {
    let mut start = sheet(3, 10.0);
    // The first row: x = 0, 1, 2, 30 with y = 1, -1, -1, 1
    for (i, x, y) in [(0, 0.0, 1.0), (1, 1.0, -1.0), (2, 2.0, -1.0), (3, 30.0, 1.0)] {
        start.points[i] = Vec3::new(x, y, 0.0);
    }
    let x_axis = Straight::Through { origin: Vec3::ZERO, direction: Vec3::X * 7.0 };
    let on = straighten(&start, &[0, 1, 2, 3], x_axis, false).unwrap();
    assert!((0..4).all(|i| near(on.points[i], Vec3::new(start.points[i].x, 0.0, 0.0))));
    let even = straighten(&start, &[3, 2, 1, 0], x_axis, true).unwrap();
    assert!((0..4).all(|i| near(even.points[i], Vec3::new(10.0 * i as f64, 0.0, 0.0))));
    // A square's corners have no one line, a flat rectangle has its long side
    let fit = straighten(
        &sheet(1, 4.0).moved(&Matrix { x: Vec3::X * 3.0, ..Matrix::IDENTITY }),
        &[0, 1],
        Straight::Fit,
        false,
    );
    assert!(near(fit.unwrap().points[1], Vec3::new(12.0, 0.0, 0.0)));
    refused(straighten(&sheet(1, 4.0), &[0, 1, 2, 3], Straight::Fit, false));
    refused(straighten(&start, &[0], Straight::Fit, false));
    refused(straighten(&start, &[0], Straight::Through { origin: Vec3::ZERO, direction: Vec3::ZERO }, false));
}

#[test]
fn cylinders_and_circles() {
    let outer: Vec<u32> = (0..12).map(|u| 8 * u).collect();
    let wide = cylindrify(&ring(), &outer, &Frame::WORLD, Some(30.0)).unwrap();
    assert!(outer.iter().all(|i| (wide.points[*i as usize].x.hypot(wide.points[*i as usize].y) - 30.0).abs() < 1e-12));
    // The outermost and the innermost point lie at 25 and 15
    let mean = cylindrify(&ring(), &[0, 4], &Frame::WORLD, None).unwrap();
    assert!(near(mean.points[0], Vec3::new(20.0, 0.0, 0.0)) && near(mean.points[4], Vec3::new(20.0, 0.0, 0.0)));
    refused(cylindrify(&ring(), &[0], &Frame::WORLD, Some(0.0)));
    refused(cylindrify(&sheet(2, 1.0), &[0], &Frame::WORLD, Some(1.0)));
    // A square is on its circle already
    let square = [4, 5, 7, 6];
    let same = round_loop(&cube(10.0), &square).unwrap();
    assert!((0..8).all(|i| near(same.points[i], cube(10.0).points[i])));
    // Four points of a circle of radius 10 around (3, 4, 5) at uneven angles
    let mut start = sheet(1, 1.0);
    let degrees: [f64; 4] = [0.0, 80.0, 200.0, 260.0];
    let loop_ = [0u32, 1, 3, 2];
    let on = |a: f64| Vec3::new(3.0 + 10.0 * a.cos(), 4.0 + 10.0 * a.sin(), 5.0);
    for (i, d) in loop_.iter().zip(degrees) {
        start.points[*i as usize] = on(d.to_radians());
    }
    let round = round_loop(&start, &loop_).unwrap();
    let (sin, cos) = degrees.iter().enumerate().fold((0.0, 0.0), |(s, c), (i, d)| {
        let rest = (d - 90.0 * i as f64).to_radians();
        (s + rest.sin(), c + rest.cos())
    });
    let first = f64::atan2(sin, cos);
    for (k, i) in loop_.iter().enumerate() {
        assert!(near(round.points[*i as usize], on(first + TAU / 4.0 * k as f64)));
    }
    refused(round_loop(&start, &[0, 1]));
    refused(round_loop(&start, &[0, 1, 0]));
    refused(round_loop(&sheet(3, 1.0), &[0, 1, 2, 3]));
}

#[test]
fn smoothing() {
    let mut start = sheet(2, 10.0);
    start.points[4].z = 8.0;
    let one = smoothen(&start, &[4], 0.5, 1, false).unwrap();
    assert!((one.points[4].z - 4.0).abs() < 1e-12);
    // Taubin's step back with μ = λ / (0.1 λ - 1)
    let kept = smoothen(&start, &[4], 0.5, 1, true).unwrap();
    assert!((kept.points[4].z - 4.0 * (1.0 + 0.5 / 0.95)).abs() < 1e-12);
    // A rim point between two others of the rim stays on the line
    let rim = smoothen(&start, &[1], 1.0, 1, false).unwrap();
    assert!(near(rim.points[1], start.points[1]));
    let all: Vec<u32> = (0..8).collect();
    let small = smoothen(&cube(9.0), &all, 1.0, 1, false).unwrap();
    assert!(near(small.points[7], Vec3::new(3.0, 3.0, 3.0)));
    let held = smoothen(&cube(9.0), &all, 1.0, 1, true).unwrap();
    let share = 1.0 / 3.0 + (1.0 / 0.9) * (2.0 / 9.0);
    assert!(near(held.points[7], Vec3::new(9.0, 9.0, 9.0) * share));
    assert!(held.is_closed() && euler(&held) == 2);
    for strength in [0.0, 1.5, f64::NAN] {
        refused(smoothen(&start, &[4], strength, 1, false));
    }
    refused(smoothen(&start, &[4], 0.5, 0, false));
    assert_eq!(smoothen(&start, &[4], 0.5, 100_000, false).unwrap_err().fault, Fault::Limit);
}

#[test]
fn even_chains() {
    let mut start = sheet(3, 10.0);
    start.points[1].x = 1.0;
    start.points[2].x = 5.0;
    let even = even_spacing(&start, &[0, 1, 2, 3]).unwrap();
    assert!((0..4).all(|i| near(even.points[i], Vec3::new(10.0 * i as f64, 0.0, 0.0))));
    // Around the square of side 30 from point 0: 120 mm in 4 steps
    let mut square = sheet(1, 30.0);
    square.points[1].x = 10.0;
    let around = even_spacing(&square, &[0, 1, 3, 2, 0]).unwrap();
    let way = |a: u32, b: u32| (square.points[a as usize] - square.points[b as usize]).length();
    let quarter = (way(0, 1) + way(1, 3) + way(3, 2) + way(2, 0)) / 4.0;
    let along = square.points[3] - square.points[1];
    let want = square.points[1] + along * ((quarter - way(0, 1)) / way(1, 3));
    assert!(near(around.points[1], want));
    assert_eq!(around.points[0], square.points[0]);
    refused(even_spacing(&start, &[0, 1]));
    refused(even_spacing(&start, &[0, 1, 0, 2]));
    refused(even_spacing(&start, &[]));
}

#[test]
fn a_rim_follows_a_curve() {
    let start = sheet(3, 10.0);
    // The whole rim on a circle
    let rim = [0, 1, 2, 3, 7, 11, 15, 14, 13, 12, 8, 4, 0];
    let circle = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 20.0 }, start: 0.0, end: TAU };
    let result = match_rim(&start, &rim, std::slice::from_ref(&circle)).unwrap();
    let on = result.on_surface().unwrap();
    for (k, p) in rim[..12].iter().enumerate() {
        let a = TAU * k as f64 / 12.0;
        assert!(near(on[*p as usize], Vec3::new(20.0 * a.cos(), 20.0 * a.sin(), 0.0)), "{k} {:?}", on[*p as usize]);
    }
    // Points inside stay
    assert_eq!(result.points[5], start.points[5]);
    // One side, with corners that hold, on two pieces that follow each other
    let mut held = start.clone();
    held.corners.insert(0, f64::INFINITY);
    held.corners.insert(3, f64::INFINITY);
    let top = Vec3::new(15.0, -15.0, 0.0);
    let way = [line(Vec3::ZERO, top), line(top, Vec3::X * 30.0)];
    let side = match_rim(&held, &[0, 1, 2, 3], &way).unwrap();
    let on = side.on_surface().unwrap();
    let leg = 15.0 * 2f64.sqrt();
    assert!(near(side.points[0], Vec3::ZERO) && near(side.points[3], Vec3::X * 30.0));
    let third = 2.0 * leg / 3.0 / leg;
    assert!(near(on[1], top * third));
    assert!(near(on[2], top + (Vec3::X * 30.0 - top) * (1.0 - third)));
    // Without corners the ends rest on their neighbours outside the chain
    let open = match_rim(&start, &[1, 2], &[line(Vec3::new(5.0, -5.0, 1.0), Vec3::new(25.0, -5.0, 1.0))]).unwrap();
    let on = open.on_surface().unwrap();
    assert!(near(on[1], Vec3::new(5.0, -5.0, 1.0)) && near(on[2], Vec3::new(25.0, -5.0, 1.0)));
    assert_eq!(open.points[0], start.points[0]);
    refused(match_rim(&start, &rim, &[line(Vec3::ZERO, Vec3::X)]));
    refused(match_rim(&start, &[0, 5], &[line(Vec3::ZERO, Vec3::X)]));
    refused(match_rim(&start, &[0, 1], &[]));
    refused(match_rim(&start, &[0], &[line(Vec3::ZERO, Vec3::X)]));
    refused(match_rim(&cube(1.0), &[0, 1], &[line(Vec3::ZERO, Vec3::X)]));
    refused(match_rim(&start, &[0, 1], &[line(Vec3::ZERO, Vec3::X), line(Vec3::Y, Vec3::Z)]));
    let mut soft = start.clone();
    soft.corners.insert(1, 2.0);
    refused(match_rim(&soft, &[0, 1], &[line(Vec3::ZERO, Vec3::X)]));
}

#[test]
fn a_sharp_edge_from_inside_holds_the_rim() {
    let mut start = sheet(2, 10.0);
    start.creases.insert([1, 4], f64::INFINITY);
    let way = [line(Vec3::new(0.0, -5.0, 0.0), Vec3::new(20.0, -5.0, 0.0))];
    let result = match_rim(&start, &[0, 1, 2], &way).unwrap();
    assert!(near(result.on_surface().unwrap()[1], Vec3::new(10.0, -5.0, 0.0)));
    start.creases.insert([1, 4], 1.0);
    refused(match_rim(&start, &[0, 1, 2], &way));
}
