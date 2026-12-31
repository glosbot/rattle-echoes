// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies turned back into cages: round trips through the smooth surface, and exact solids against closed formulas.

use body::{Shapes, measure};
use feature::{End, cone, cuboid, sphere};
use form::{Cage, CageOptions, Division, Faces, Limits, cage_of, smooth_body};
use geom::Frame;
use num::{Fault, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// The surface of a block of nx by ny by nz cubes of side `s`.
fn block([nx, ny, nz]: [usize; 3], s: f64) -> Cage {
    let size = [nx, ny, nz];
    let mut known: BTreeMap<[usize; 3], u32> = BTreeMap::new();
    let mut points = Vec::new();
    let mut faces = Vec::new();
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for high in [false, true] {
            for a in 0..size[u] {
                for b in 0..size[v] {
                    let mut face: Vec<u32> = [(a, b), (a + 1, b), (a + 1, b + 1), (a, b + 1)]
                        .iter()
                        .map(|&(a, b)| {
                            let mut key = [0; 3];
                            (key[axis], key[u], key[v]) = (if high { size[axis] } else { 0 }, a, b);
                            *known.entry(key).or_insert_with(|| {
                                points.push(Vec3::new(key[0] as f64, key[1] as f64, key[2] as f64) * s);
                                points.len() as u32 - 1
                            })
                        })
                        .collect();
                    if !high {
                        face.reverse();
                    }
                    faces.push(face);
                }
            }
        }
    }
    Cage::new(points, faces).unwrap()
}

fn sheet(n: usize, m: usize) -> Cage {
    let points = (0..=n).flat_map(|i| {
        (0..=m).map(move |j| Vec3::new(10.0 * i as f64, 10.0 * j as f64, ((i * 3 + j * 5) % 7) as f64 / 6.0))
    });
    let id = |i: usize, j: usize| (i * (m + 1) + j) as u32;
    let faces = (0..n).flat_map(|i| (0..m).map(move |j| vec![id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)]));
    Cage::new(points.collect(), faces.collect()).unwrap()
}

/// Every point of one cage has a point of the other at the same place, and the faces are as many.
fn same(a: &Cage, b: &Cage, within: f64) {
    assert_eq!((a.points.len(), a.faces.len()), (b.points.len(), b.faces.len()));
    for p in &a.points {
        let off = b.points.iter().map(|q| (*p - *q).length()).fold(f64::INFINITY, f64::min);
        assert!(off < within, "{p:?} is {off} mm off");
    }
}

fn back(cage: &Cage) -> (Cage, f64) {
    let mut shapes = Shapes::default();
    let (body, _) = smooth_body(&mut shapes, cage, Faces::Each, &Limits::default()).unwrap();
    let made = cage_of(&shapes, &body, &CageOptions::default()).unwrap();
    made.cage.check().unwrap();
    (made.cage, made.distance)
}

fn euler(cage: &Cage) -> i64 {
    cage.points.len() as i64 - cage.edges().len() as i64 + cage.faces.len() as i64
}

#[test]
fn a_cube_comes_back() {
    let cube = block([1, 1, 1], 10.0);
    let (again, distance) = back(&cube);
    same(&cube, &again, 1e-6);
    assert!(again.is_closed() && again.creases.is_empty() && again.corners.is_empty());
    assert!(distance < 1e-3, "{distance}");
}

#[test]
fn a_divided_box_comes_back() {
    let start = block([3, 2, 1], 10.0);
    let (again, distance) = back(&start);
    same(&start, &again, 1e-6);
    assert_eq!(euler(&again), 2);
    assert!(distance < 1e-3, "{distance}");
}

#[test]
fn an_open_sheet_comes_back() {
    let start = sheet(3, 3);
    let (again, distance) = back(&start);
    same(&start, &again, 1e-6);
    assert!(!again.is_closed() && again.corners.is_empty() && again.creases.is_empty());
    assert_eq!(euler(&again), 1);
    assert!(distance < 1e-3, "{distance}");
}

#[test]
fn a_creased_cube_comes_back() {
    let points = (0..8).map(|i| {
        let at = |bit: usize| f64::from(i >> bit & 1) * 10.0;
        Vec3::new(at(0), at(1), at(2))
    });
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut start = Cage::new(points.collect(), faces.iter().map(|f| f.to_vec()).collect()).unwrap();
    for bottom in [[0, 1], [0, 2], [1, 3], [2, 3]] {
        start.creases.insert(bottom, f64::INFINITY);
    }
    let (again, distance) = back(&start);
    same(&start, &again, 1e-6);
    assert_eq!(again.creases.len(), 4);
    assert!(again.corners.is_empty());
    assert!(distance < 1e-3, "{distance}");
}

#[test]
fn a_block_keeps_its_edges_and_corners() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(30.0, 20.0, 10.0)).unwrap();
    let made = cage_of(&shapes, &body, &CageOptions::default()).unwrap();
    assert_eq!((made.cage.points.len(), made.cage.faces.len(), made.cage.creases.len()), (8, 6, 12));
    // Three sharp edges meet at each corner, so the surface is the block itself
    assert!(made.distance < 1e-9, "{}", made.distance);
    let (surface, _) = smooth_body(&mut shapes, &made.cage, Faces::Large, &Limits::default()).unwrap();
    assert!((measure(&shapes, &surface).unwrap().volume - 6000.0).abs() < 1e-6);
}

#[test]
fn a_block_divided_by_length_far_from_the_origin() {
    let mut shapes = Shapes::default();
    let place = Frame { origin: Vec3::new(1e5, -2e5, 3e5), ..Frame::WORLD };
    let body = cuboid(&mut shapes, &place, Vec3::new(30.0, 20.0, 10.0)).unwrap();
    let options = CageOptions { division: Division::Side(10.0), ..CageOptions::default() };
    let made = cage_of(&shapes, &body, &options).unwrap();
    // 3 x 2 x 1 steps: 22 faces
    assert_eq!(made.cage.faces.len(), 2 * (3 * 2 + 3 + 2));
    assert_eq!(euler(&made.cage), 2);
    assert!(made.distance < 1e-6, "{}", made.distance);
}

#[test]
fn a_cylinder_becomes_a_tube_of_faces_with_two_caps() {
    let mut shapes = Shapes::default();
    let end = |z: f64| End { centre: Vec3::new(0.0, 0.0, z), radius: 10.0 };
    let body = cone(&mut shapes, end(0.0), end(30.0)).unwrap();
    for (steps, wide) in [(2, 8), (4, 16)] {
        let options = CageOptions { division: Division::Steps(steps), ..CageOptions::default() };
        let made = cage_of(&shapes, &body, &options).unwrap();
        let cage = &made.cage;
        cage.check().unwrap();
        assert!(cage.is_closed() && euler(cage) == 2);
        // Each cap has steps by steps faces, the wall wide by steps
        assert_eq!(cage.faces.len(), 2 * (steps * steps) as usize + wide * steps as usize);
        assert_eq!(cage.creases.len(), 2 * wide);
        assert!(cage.corners.is_empty(), "{:?}", cage.corners);
        assert!(made.distance < 0.1, "{}", made.distance);
    }
    let fine = CageOptions { division: Division::Side(3.0), ..CageOptions::default() };
    let made = cage_of(&shapes, &body, &fine).unwrap();
    assert!(made.distance < 0.02, "{}", made.distance);
    let (surface, _) = smooth_body(&mut shapes, &made.cage, Faces::Large, &Limits::default()).unwrap();
    let volume = measure(&shapes, &surface).unwrap().volume;
    assert!((volume / (PI * 3000.0) - 1.0).abs() < 2e-3, "{volume}");
}

#[test]
fn a_ball_becomes_a_rounded_cube() {
    let mut shapes = Shapes::default();
    let body = sphere(&mut shapes, Vec3::new(5.0, 0.0, 0.0), 10.0).unwrap();
    let options = CageOptions { division: Division::Steps(4), ..CageOptions::default() };
    let made = cage_of(&shapes, &body, &options).unwrap();
    assert_eq!(made.cage.faces.len(), 6 * 16);
    assert!(made.cage.is_closed() && euler(&made.cage) == 2 && made.cage.creases.is_empty());
    assert!(made.distance < 0.05, "{}", made.distance);
    let (surface, _) = smooth_body(&mut shapes, &made.cage, Faces::Large, &Limits::default()).unwrap();
    let volume = measure(&shapes, &surface).unwrap().volume;
    assert!((volume / (4.0 / 3.0 * PI * 1000.0) - 1.0).abs() < 5e-3, "{volume}");
}

#[test]
fn a_cone_with_a_tip_is_close() {
    let mut shapes = Shapes::default();
    let bottom = End { centre: Vec3::ZERO, radius: 10.0 };
    let top = End { centre: Vec3::new(0.0, 0.0, 10.0), radius: 0.0 };
    let body = cone(&mut shapes, bottom, top).unwrap();
    let options = CageOptions { division: Division::Steps(4), ..CageOptions::default() };
    let made = cage_of(&shapes, &body, &options).unwrap();
    made.cage.check().unwrap();
    assert!(made.cage.is_closed() && euler(&made.cage) == 2);
    assert!(made.distance < 1.0, "{}", made.distance);
}

#[test]
fn wrong_input_is_refused() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(1.0, 1.0, 1.0)).unwrap();
    let with = |division, crease_angle| cage_of(&shapes, &body, &CageOptions { division, crease_angle });
    for (division, angle) in [
        (Division::Steps(0), 0.5),
        (Division::Side(0.0), 0.5),
        (Division::Side(f64::NAN), 0.5),
        (Division::Steps(1), 0.0),
        (Division::Steps(1), 4.0),
    ] {
        assert_eq!(with(division, angle).unwrap_err().fault, Fault::Refused);
    }
    assert_eq!(with(Division::Steps(5000), 0.5).unwrap_err().fault, Fault::Limit);
    assert_eq!(with(Division::Side(1e-6), 0.5).unwrap_err().fault, Fault::Limit);
    let empty = body::Body { mesh: body::Mesh::default(), solid: true };
    assert_eq!(cage_of(&shapes, &empty, &CageOptions::default()).unwrap_err().fault, Fault::Refused);
}

#[test]
fn a_face_with_a_hole_is_missing() {
    let mut shapes = Shapes::default();
    let plate = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(30.0, 30.0, 5.0)).unwrap();
    let end = |z: f64| End { centre: Vec3::new(0.0, 0.0, z), radius: 5.0 };
    let pin = cone(&mut shapes, end(-10.0), end(10.0)).unwrap();
    let drilled = body::cut(&shapes, &plate, &[&pin]).unwrap();
    let error = cage_of(&shapes, &drilled, &CageOptions::default()).unwrap_err();
    assert_eq!(error.fault, Fault::Missing, "{error:?}");
}
