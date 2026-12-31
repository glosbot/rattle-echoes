// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Clashes of the parts of an assembly against closed formulas, brute force and hand-worked sizes.

use crate::shapes::{Random, v};
use body::measure::{Clash, ClashKind, ClashOptions, Thing, Tree, apart, clashes};
use body::{Body, Mesh, Shapes, cut, measure, topology};
use feature::{Axis, End, cone, cuboid, sphere, torus};
use geom::Frame;
use num::{Fault, Matrix, Vec3};
use std::f64::consts::PI;

pub fn shift(x: f64, y: f64, z: f64) -> Matrix {
    Matrix { origin: v(x, y, z), ..Matrix::IDENTITY }
}

pub fn block(shapes: &mut Shapes, min: Vec3, size: Vec3) -> Body {
    cuboid(shapes, &Frame { origin: min + size / 2.0, ..Frame::WORLD }, size).unwrap()
}

pub fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

pub fn ball(shapes: &mut Shapes, radius: f64) -> Body {
    sphere(shapes, Vec3::ZERO, radius).unwrap()
}

pub fn ring(shapes: &mut Shapes, along: Vec3, major: f64, minor: f64) -> Body {
    torus(shapes, &Axis { origin: Vec3::ZERO, direction: along }, major, minor).unwrap()
}

pub fn options(clearance: f64, touching: bool) -> ClashOptions {
    ClashOptions { clearance, touching }
}

fn list(shapes: &Shapes, parts: &[(&Body, Matrix)], clearance: f64) -> Vec<Clash> {
    clashes(shapes, parts, options(clearance, true)).unwrap()
}

/// The volume of the one overlap, and whether the common body that it brings has that volume.
fn volume(found: &[Clash]) -> f64 {
    let [Clash { kind: ClashKind::Overlap { volume, shapes, body, .. }, .. }] = found else { panic!("{found:?}") };
    assert!((measure(shapes, body).unwrap().volume - volume).abs() < 1e-9 * volume);
    *volume
}

fn about(have: f64, want: f64, part: f64) {
    assert!((have - want).abs() <= part * want.abs().max(1.0), "{have} instead of {want}");
}

/// The volume that two balls of one radius share at a distance `d` of their centres.
fn lens(r: f64, d: f64) -> f64 {
    PI * (4.0 * r + d) * (2.0 * r - d).powi(2) / 12.0
}

#[test]
fn two_balls_share_a_lens() {
    let mut shapes = Shapes::default();
    let one = ball(&mut shapes, 10.0);
    for d in [19.0, 12.0, 2.0] {
        let found = list(&shapes, &[(&one, Matrix::IDENTITY), (&one, shift(0.0, d, 0.0))], 0.0);
        about(volume(&found), lens(10.0, d), 1e-6);
        let ClashKind::Overlap { centre, .. } = found[0].kind else { unreachable!() };
        assert!((centre - v(0.0, d / 2.0, 0.0)).length() < 1e-3, "{centre:?}");
    }
}

#[test]
fn copies_of_a_block_in_a_row() {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0));
    let parts: Vec<_> = [0.0, 9.0, 18.0, 40.0].map(|x| (&cube, shift(x, 0.0, 0.0))).to_vec();
    let found = list(&shapes, &parts, 0.0);
    assert_eq!(found.iter().map(|c| c.parts).collect::<Vec<_>>(), [[0, 1], [1, 2]]);
    for clash in &found {
        let ClashKind::Overlap { volume, .. } = clash.kind else { panic!("{clash:?}") };
        about(volume, 100.0, 1e-9);
    }
}

#[test]
fn a_shaft_in_a_bearing() {
    let mut shapes = Shapes::default();
    let outer = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 10.0), 9.0);
    let hole = rod(&mut shapes, v(0.0, 0.0, -1.0), v(0.0, 0.0, 11.0), 5.02);
    let bearing = cut(&shapes, &outer, &[&hole]).unwrap();
    let shaft = rod(&mut shapes, v(0.0, 0.0, -5.0), v(0.0, 0.0, 15.0), 5.0);
    let parts = [(&bearing, Matrix::IDENTITY), (&shaft, Matrix::IDENTITY)];
    assert!(list(&shapes, &parts, 0.0).is_empty());
    assert!(list(&shapes, &parts, 0.019).is_empty());
    let found = list(&shapes, &parts, 0.05);
    let [Clash { kind: ClashKind::Near { gap }, .. }] = &found[..] else { panic!("{found:?}") };
    assert!((gap.distance - 0.02).abs() < 1e-7, "{gap:?}");
    // A shaft that is 0.02 mm too thick presses into it.
    let thick = rod(&mut shapes, v(0.0, 0.0, -5.0), v(0.0, 0.0, 15.0), 5.04);
    let found = list(&shapes, &[(&bearing, Matrix::IDENTITY), (&thick, Matrix::IDENTITY)], 0.0);
    about(volume(&found), PI * (5.04f64.powi(2) - 5.02f64.powi(2)) * 10.0, 1e-4);
}

#[test]
fn a_pin_that_stands_on_a_plate_only_touches() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, v(-10.0, -10.0, -2.0), v(20.0, 20.0, 2.0));
    let pin = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 8.0), 3.0);
    let parts = [(&plate, Matrix::IDENTITY), (&pin, Matrix::IDENTITY)];
    assert!(clashes(&shapes, &parts, options(0.0, false)).unwrap().is_empty());
    assert!(clashes(&shapes, &parts, options(0.5, false)).unwrap().is_empty());
    let found = list(&shapes, &parts, 0.0);
    let [Clash { kind: ClashKind::Touch { area, at, shapes: on, contact }, .. }] = &found[..] else {
        panic!("{found:?}")
    };
    about(*area, PI * 9.0, 1e-6);
    about(measure(on, contact).unwrap().area, PI * 9.0, 1e-6);
    assert!(at.z.abs() < 1e-6, "{at:?}");
}

#[test]
fn a_rod_that_lies_on_a_plate_touches_in_a_line() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, v(-10.0, -10.0, -2.0), v(20.0, 20.0, 2.0));
    let lying = rod(&mut shapes, v(-6.0, 0.0, 4.0), v(6.0, 0.0, 4.0), 4.0);
    let found = list(&shapes, &[(&plate, Matrix::IDENTITY), (&lying, Matrix::IDENTITY)], 0.0);
    let [Clash { kind: ClashKind::Touch { area, at, contact, .. }, .. }] = &found[..] else { panic!("{found:?}") };
    assert!(*area == 0.0 && contact.mesh.triangles.is_empty() && at.z.abs() < 1e-6, "{found:?}");
    // Lifted by 0.001 mm it is apart.
    let found = list(&shapes, &[(&plate, Matrix::IDENTITY), (&lying, shift(0.0, 0.0, 0.001))], 0.01);
    let [Clash { kind: ClashKind::Near { gap }, .. }] = &found[..] else { panic!("{found:?}") };
    assert!((gap.distance - 0.001).abs() < 1e-7, "{gap:?}");
}

#[test]
fn a_body_inside_another_one() {
    let mut shapes = Shapes::default();
    let case = block(&mut shapes, Vec3::ZERO, v(30.0, 30.0, 30.0));
    let marble = ball(&mut shapes, 4.0);
    let found = list(&shapes, &[(&case, Matrix::IDENTITY), (&marble, shift(15.0, 14.0, 13.0))], 0.0);
    about(volume(&found), 4.0 / 3.0 * PI * 64.0, 1e-6);
}

#[test]
fn rings_that_are_linked_but_apart() {
    let mut shapes = Shapes::default();
    let flat = ring(&mut shapes, Vec3::Z, 10.0, 2.0);
    let upright = ring(&mut shapes, Vec3::Y, 10.0, 2.0);
    let parts = [(&flat, Matrix::IDENTITY), (&upright, shift(10.0, 0.0, 0.0))];
    assert!(list(&shapes, &parts, 5.9).is_empty());
    let found = list(&shapes, &parts, 6.1);
    // Every point of the one circle is 10 mm from the other one.
    let [Clash { kind: ClashKind::Near { gap }, .. }] = &found[..] else { panic!("{found:?}") };
    assert!((gap.distance - 6.0).abs() < 1e-7, "{gap:?}");
}

#[test]
fn crossing_rods_share_the_solid_of_steinmetz() {
    let mut shapes = Shapes::default();
    let r = 4.0;
    let one = rod(&mut shapes, v(0.0, 0.0, -10.0), v(0.0, 0.0, 10.0), r);
    let two = rod(&mut shapes, v(-10.0, 0.0, 0.0), v(10.0, 0.0, 0.0), r);
    let found = list(&shapes, &[(&one, Matrix::IDENTITY), (&two, Matrix::IDENTITY)], 0.0);
    about(volume(&found), 16.0 * r * r * r / 3.0, 1e-4);
}

#[test]
fn mirrored_and_turned_copies() {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, v(2.0, 0.0, 0.0), v(10.0, 10.0, 10.0));
    // Mirrored at x = 0 and moved back by 5: it covers x from -7 to 3, the original from 2 to 12.
    let mirrored = Matrix { x: -Vec3::X, y: Vec3::Y, z: Vec3::Z, origin: v(5.0, 0.0, 0.0) };
    let found = list(&shapes, &[(&cube, Matrix::IDENTITY), (&cube, mirrored)], 0.0);
    about(volume(&found), 100.0, 1e-9);
    // A quarter turn around z puts it at x from -10 to 0: with a gap of 2 mm.
    let turned = Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: Vec3::ZERO };
    let found = list(&shapes, &[(&cube, Matrix::IDENTITY), (&cube, turned)], 3.0);
    let [Clash { kind: ClashKind::Near { gap }, .. }] = &found[..] else { panic!("{found:?}") };
    assert!((gap.distance - 2.0).abs() < 1e-9, "{gap:?}");
}

#[test]
fn far_from_the_origin() {
    let mut shapes = Shapes::default();
    let one = ball(&mut shapes, 3.0);
    let far = |x: f64| shift(1e5 + x, -2e5, 3e5);
    let found = list(&shapes, &[(&one, far(0.0)), (&one, far(5.0))], 0.0);
    about(volume(&found), lens(3.0, 5.0), 1e-5);
}

#[test]
fn a_tiny_pin_in_a_huge_plate() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, v(2000.0, 2000.0, 10.0));
    let pin = rod(&mut shapes, v(1234.0, 567.0, 9.9), v(1234.0, 567.0, 12.0), 0.05);
    let found = list(&shapes, &[(&plate, Matrix::IDENTITY), (&pin, Matrix::IDENTITY)], 0.0);
    about(volume(&found), PI * 0.0025 * 0.1, 1e-3);
}

#[test]
fn two_parts_in_the_same_place_share_all() {
    let mut shapes = Shapes::default();
    let one = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 6.0), 2.0);
    let found = list(&shapes, &[(&one, Matrix::IDENTITY), (&one, Matrix::IDENTITY)], 0.0);
    about(volume(&found), PI * 24.0, 1e-6);
}

/// Sixty boxes at random: the sweep finds the same pairs as looking at all pairs, and the volumes and gaps are those
/// of boxes that lie along the axes.
#[test]
fn boxes_at_random_against_all_pairs() {
    let mut random = Random(7);
    let mut shapes = Shapes::default();
    let boxes: Vec<(Vec3, Vec3)> = (0..60)
        .map(|_| {
            let size = v(1.0 + 3.0 * random.next(), 1.0 + 3.0 * random.next(), 1.0 + 3.0 * random.next());
            (random.point(7.0), size)
        })
        .collect();
    let bodies: Vec<Body> = boxes.iter().map(|&(_, size)| block(&mut shapes, Vec3::ZERO, size)).collect();
    let parts: Vec<_> = bodies.iter().zip(&boxes).map(|(b, &(at, _))| (b, shift(at.x, at.y, at.z))).collect();
    let found = list(&shapes, &parts, 0.5);
    let mut wanted = Vec::new();
    for i in 0..60 {
        for j in i + 1..60 {
            let (a, b) = (boxes[i], boxes[j]);
            let axis = |p: f64, q: f64, s: f64, t: f64| (p + s).min(q + t) - p.max(q);
            let over =
                [axis(a.0.x, b.0.x, a.1.x, b.1.x), axis(a.0.y, b.0.y, a.1.y, b.1.y), axis(a.0.z, b.0.z, a.1.z, b.1.z)];
            let gap = over.map(|o| (-o).max(0.0));
            let distance = (gap[0] * gap[0] + gap[1] * gap[1] + gap[2] * gap[2]).sqrt();
            if over.iter().all(|&o| o > 0.0) {
                wanted.push(([i, j], true, over[0] * over[1] * over[2]));
            } else if distance < 0.5 {
                wanted.push(([i, j], false, distance));
            }
        }
    }
    let have: Vec<_> = found
        .iter()
        .map(|c| match &c.kind {
            ClashKind::Overlap { volume, .. } => (c.parts, true, *volume),
            ClashKind::Near { gap } => (c.parts, false, gap.distance),
            ClashKind::Touch { .. } => (c.parts, false, 0.0),
        })
        .collect();
    assert!(wanted.len() > 40, "{}", wanted.len());
    assert_eq!(have.len(), wanted.len(), "{have:?}\n{wanted:?}");
    for (have, wanted) in have.iter().zip(&wanted) {
        assert_eq!((have.0, have.1), (wanted.0, wanted.1));
        about(have.2, wanted.2, 1e-7);
    }
}

/// Every pair of the sweep and every pair that it left out agree with `apart`, on round parts.
#[test]
fn balls_and_rods_at_random_against_apart() {
    let mut random = Random(11);
    let mut shapes = Shapes::default();
    let marble = ball(&mut shapes, 1.5);
    let pin = rod(&mut shapes, v(0.0, 0.0, -2.0), v(0.0, 0.0, 2.0), 0.8);
    let parts: Vec<_> = (0..24)
        .map(|k| {
            let at = random.point(5.0);
            (if k % 2 == 0 { &marble } else { &pin }, shift(at.x, at.y, at.z))
        })
        .collect();
    let found = list(&shapes, &parts, 0.3);
    let worked: Vec<_> =
        parts.iter().map(|(body, _)| (topology(&shapes, body).unwrap(), Tree::new(&body.mesh).unwrap())).collect();
    let thing =
        |k: usize| Thing::Body { shapes: &shapes, mesh: &parts[k].0.mesh, topology: &worked[k].0, tree: &worked[k].1 };
    for i in 0..24 {
        for j in i + 1..24 {
            let place = Matrix { origin: parts[j].1.origin - parts[i].1.origin, ..Matrix::IDENTITY };
            let distance = apart(&thing(i), &thing(j), &place).unwrap().distance;
            let listed = found.iter().find(|c| c.parts == [i, j]);
            assert_eq!(listed.is_some(), distance < 0.3, "{i} {j} {distance} {listed:?}");
            match listed.map(|c| &c.kind) {
                Some(ClashKind::Near { gap }) => about(gap.distance, distance, 1e-7),
                Some(_) => assert!(distance <= 1e-6, "{i} {j} {distance}"),
                None => {}
            }
        }
    }
}

#[test]
fn wrong_input_is_refused() {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, v(1.0, 1.0, 1.0));
    let here = Matrix::IDENTITY;
    let run = |a: &Body, place: Matrix, options_: ClashOptions| {
        clashes(&shapes, &[(&cube, here), (a, place)], options_).map(|found| found.len()).unwrap_err().fault
    };
    let open = Body { mesh: cube.mesh.clone(), solid: false };
    assert_eq!(run(&open, here, options(0.0, false)), Fault::Refused);
    let empty = Body { mesh: Mesh::default(), solid: true };
    assert_eq!(run(&empty, here, options(0.0, false)), Fault::Refused);
    let larger = Matrix { x: Vec3::X * 2.0, y: Vec3::Y * 2.0, z: Vec3::Z * 2.0, origin: Vec3::ZERO };
    assert_eq!(run(&cube, larger, options(0.0, false)), Fault::Refused);
    let stretched = Matrix { x: Vec3::X * 2.0, ..Matrix::IDENTITY };
    assert_eq!(run(&cube, stretched, options(0.0, false)), Fault::Refused);
    assert_eq!(run(&cube, shift(f64::NAN, 0.0, 0.0), options(0.0, false)), Fault::Refused);
    for clearance in [f64::NAN, -1.0, f64::INFINITY] {
        assert_eq!(run(&cube, here, options(clearance, false)), Fault::Argument);
    }
    assert!(clashes(&shapes, &[], options(0.0, false)).unwrap().is_empty());
    assert!(clashes(&shapes, &[(&cube, here)], options(9.0, true)).unwrap().is_empty());
}

/// A thousand small parts of which some hundred have neighbours. Run with `--release` to see how long it takes.
#[test]
#[ignore = "a measure of speed; about 1 s with --release"]
fn a_thousand_parts() {
    let mut random = Random(3);
    let mut shapes = Shapes::default();
    let marble = ball(&mut shapes, 1.0);
    let cube = block(&mut shapes, v(-1.0, -1.0, -1.0), v(2.0, 2.0, 2.0));
    let pin = rod(&mut shapes, v(0.0, 0.0, -2.0), v(0.0, 0.0, 2.0), 0.5);
    let parts: Vec<_> = (0..1000)
        .map(|k| {
            let at = random.point(19.0);
            ([&marble, &cube, &pin][k % 3], shift(at.x, at.y, at.z))
        })
        .collect();
    let began = std::time::Instant::now();
    let found = list(&shapes, &parts, 0.0);
    let overlaps = found.iter().filter(|c| matches!(c.kind, ClashKind::Overlap { .. })).count();
    println!("{} parts, {} clashes, {overlaps} overlaps, {:?}", parts.len(), found.len(), began.elapsed());
    let near = clashes(&shapes, &parts, options(0.2, false)).unwrap().len();
    println!("with a clearance of 0.2 mm: {near} clashes, {:?} for both runs", began.elapsed());
}
