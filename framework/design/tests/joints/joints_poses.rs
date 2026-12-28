// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Several joints: chains, rings, parts that nothing holds.

use crate::{at, near, refused, v};
use design::{Joint, Motion, Rattle, Session, poses};
use geom::Frame;
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

/// A hinge around z at a point of space, between parts that stand as built at these places.
fn hinge(parts: [u32; 2], places: &[Matrix], point: Vec3, value: f64) -> Joint {
    let first = places[parts[0] as usize];
    let place = Frame { origin: point - first.origin, ..Frame::WORLD };
    let motions = Motion::revolute(&place, Vec3::Z).unwrap();
    let motions = motions.into_iter().map(|motion| Motion { value, ..motion }).collect();
    Joint::as_built(parts, parts.map(|part| places[part as usize]), motions).unwrap()
}

/// Links of 10 mm in a row along x, each with its origin at its first hinge. Part 0 is the ground.
const ROW: [Matrix; 4] = [
    Matrix::IDENTITY,
    Matrix::IDENTITY,
    Matrix { origin: Vec3 { x: 10.0, y: 0.0, z: 0.0 }, ..Matrix::IDENTITY },
    Matrix { origin: Vec3 { x: 20.0, y: 0.0, z: 0.0 }, ..Matrix::IDENTITY },
];

fn row(turns: [f64; 3]) -> Vec<Joint> {
    (0..3).map(|i| hinge([i as u32, i as u32 + 1], &ROW, v(10.0 * i as f64, 0.0, 0.0), turns[i])).collect()
}

const TIP: Vec3 = Vec3 { x: 10.0, y: 0.0, z: 0.0 };

#[test]
fn a_chain() {
    let turns = [0.3f64, 0.5, -1.1];
    let mut joints = row(turns);
    let placed = poses(&ROW, &[0], &joints).unwrap();
    let (mut tip, mut angle) = (Vec3::ZERO, 0.0f64);
    for (link, turn) in placed[1..].iter().zip(turns) {
        near(link.origin, tip);
        angle += turn;
        tip = tip + v(angle.cos(), angle.sin(), 0.0) * 10.0;
        near(link.point(TIP), tip);
    }
    // The order of the joints does not matter.
    joints.reverse();
    let other = poses(&ROW, &[0], &joints).unwrap();
    for (a, b) in placed.iter().zip(&other) {
        near(a.origin, b.origin);
        near(a.x, b.x);
    }
}

#[test]
fn the_last_link_is_held() {
    // With the last link grounded, a quarter turn in the first hinge moves the ground, the other way round.
    let placed = poses(&ROW, &[3], &row([FRAC_PI_2, 0.0, 0.0])).unwrap();
    assert_eq!(placed[3], ROW[3]);
    near(placed[1].origin, Vec3::ZERO);
    near(placed[0].point(TIP), v(0.0, -10.0, 0.0));
}

#[test]
fn nothing_is_grounded() {
    // Part 1 carries the others although its number is not the lowest; part 3 has no joint.
    let places = [at(10.0, 0.0, 0.0), Matrix::IDENTITY, at(20.0, 0.0, 0.0), at(0.0, 0.0, 50.0)];
    let joints = [hinge([0, 2], &places, v(20.0, 0.0, 0.0), 0.0), hinge([1, 0], &places, v(10.0, 0.0, 0.0), FRAC_PI_2)];
    let placed = poses(&places, &[], &joints).unwrap();
    assert_eq!([placed[1], placed[3]], [places[1], places[3]]);
    near(placed[0].point(TIP), v(10.0, 10.0, 0.0));
    near(placed[2].point(TIP), v(10.0, 20.0, 0.0));
    assert_eq!(poses(&places, &[], &[]).unwrap(), places);
}

/// The ground, two cranks of 10 mm at x = 0 and x = 30, and the rod between their ends.
#[test]
fn a_ring() {
    let places = [Matrix::IDENTITY, Matrix::IDENTITY, at(30.0, 0.0, 0.0), at(0.0, 10.0, 0.0)];
    let ring = |turns: [f64; 4]| {
        [
            hinge([0, 1], &places, Vec3::ZERO, turns[0]),
            hinge([0, 2], &places, v(30.0, 0.0, 0.0), turns[1]),
            hinge([1, 3], &places, v(0.0, 10.0, 0.0), turns[2]),
            hinge([2, 3], &places, v(30.0, 10.0, 0.0), turns[3]),
        ]
    };
    // Both cranks turn alike and the rod stays level.
    let placed = poses(&places, &[0], &ring([0.7, 0.7, -0.7, -0.7])).unwrap();
    near(placed[3].x, Vec3::X);
    near(placed[3].origin, v(-10.0 * 0.7f64.sin(), 10.0 * 0.7f64.cos(), 0.0));
    // One crank alone would tear the rod off.
    let torn = poses(&places, &[0], &ring([0.7, 0.0, -0.7, 0.0]));
    refused(torn.clone(), "contradicts the other joints, part 3 would stand in two places");
    refused(torn, "0.000000° apart");
    // The rod's ends meet but it is turned.
    refused(poses(&places, &[0], &ring([0.0, 0.0, 0.0, PI])), "180.000000° apart");
}

#[test]
fn two_grounded_parts() {
    let joint = |value: f64| [hinge([0, 1], &ROW, Vec3::ZERO, value)];
    assert_eq!(poses(&ROW, &[0, 1], &joint(0.0)).unwrap(), ROW);
    refused(poses(&ROW, &[0, 1], &joint(0.1)), "contradicts");
}

#[test]
fn what_is_no_assembly() {
    let joint = |parts: [u32; 2]| Joint { parts, rest: Matrix::IDENTITY, motions: Vec::new() };
    refused(poses(&ROW, &[0], &[joint([1, 1])]), "needs two of them");
    refused(poses(&ROW, &[0], &[joint([1, 4])]), "there are 4 parts");
    refused(poses(&ROW, &[4], &[]), "cannot be grounded");
    let mirrored = Matrix { x: -Vec3::X, ..Matrix::IDENTITY };
    refused(poses(&[mirrored, ROW[0]], &[], &[]), "not scaled or mirrored");
    refused(Joint::as_built([0, 1], [ROW[0], mirrored], Vec::new()), "not scaled or mirrored");
}

/// A cover on a box inside a case that stands turned in the design: the pose is worked out in the design's coordinates
/// and set on the occurrences.
#[test]
fn a_pose_goes_into_the_design() {
    let mut session = Session::new(Rc::new(Rattle));
    let turned = Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: v(100.0, 0.0, 0.0) };
    let case = session.add_new_component(session.root(), turned).unwrap();
    let inside = session.occurrence(case).unwrap().component;
    let [a, b] = [0.0, 20.0].map(|z| session.add_new_component(inside, at(0.0, 0.0, z)).unwrap());
    let paths = [vec![case, a], vec![case, b]];
    let places = [0, 1].map(|i| session.path_matrix(&paths[i]).unwrap());

    // The hinge is the rear upper edge of the box, y = 40 and z = 20, and the cover opens by a right angle.
    let rear = Frame { origin: v(0.0, 40.0, 20.0), ..Frame::WORLD };
    let [open] = Motion::revolute(&rear, -Vec3::X).unwrap()[..] else { panic!() };
    let joint = Joint::as_built([0, 1], places, vec![Motion { value: FRAC_PI_2, ..open }]).unwrap();
    let placed = poses(&places, &[0], &[joint]).unwrap();
    for (path, place) in paths.iter().zip(&placed) {
        session.set_path_matrix(path, *place).unwrap();
    }
    // The cover's front edge, y = 0, now stands 40 mm above the hinge.
    near(session.occurrence(b).unwrap().place.point(Vec3::ZERO), v(0.0, 40.0, 60.0));
    near(session.path_matrix(&paths[1]).unwrap().point(Vec3::ZERO), v(60.0, 0.0, 60.0));
    near(session.occurrence(a).unwrap().place.origin, Vec3::ZERO);
}
