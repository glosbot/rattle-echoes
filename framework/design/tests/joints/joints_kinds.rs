// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Each kind of joint between two parts, driven to values.

use crate::{at, near, refused, v};
use design::{Joint, Motion, poses};
use geom::Frame;
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

/// Where a point of the second part is when the joint has these values. The first part is grounded at the origin and
/// the second one was built 5 mm above it.
fn driven(motions: Vec<Motion>, values: &[f64], point: Vec3) -> Vec3 {
    assert_eq!(motions.len(), values.len());
    let places = [Matrix::IDENTITY, at(0.0, 0.0, 5.0)];
    let motions = motions.into_iter().zip(values).map(|(motion, value)| Motion { value: *value, ..motion }).collect();
    let joint = Joint::as_built([0, 1], places, motions).unwrap();
    let placed = poses(&places, &[0], &[joint]).unwrap();
    assert_eq!(placed[0], places[0]);
    placed[1].point(point)
}

/// The joint stands at (10, 0, 5).
const PLACE: Frame = Frame { origin: Vec3 { x: 10.0, y: 0.0, z: 5.0 }, ..Frame::WORLD };
/// In the second part, so at (13, 0, 5) as built.
const POINT: Vec3 = Vec3 { x: 13.0, y: 0.0, z: 0.0 };

#[test]
fn rigid() {
    near(driven(Vec::new(), &[], POINT), v(13.0, 0.0, 5.0));
}

#[test]
fn revolute() {
    let hinge = || Motion::revolute(&PLACE, Vec3::Z).unwrap();
    near(driven(hinge(), &[0.0], POINT), v(13.0, 0.0, 5.0));
    near(driven(hinge(), &[FRAC_PI_2], POINT), v(10.0, 3.0, 5.0));
    near(driven(hinge(), &[-PI], POINT), v(7.0, 0.0, 5.0));
    // A lid's hinge along y goes up with a negative angle.
    near(driven(Motion::revolute(&PLACE, Vec3::Y * 4.0).unwrap(), &[-FRAC_PI_2], POINT), v(10.0, 0.0, 8.0));
}

#[test]
fn slider() {
    near(driven(Motion::slider(&PLACE, v(0.0, 3.0, 4.0)).unwrap(), &[10.0], POINT), v(13.0, 6.0, 13.0));
}

#[test]
fn cylindrical() {
    let motions = Motion::cylindrical(&PLACE, Vec3::Z).unwrap();
    near(driven(motions, &[FRAC_PI_2, 7.0], POINT), v(10.0, 3.0, 12.0));
}

#[test]
fn pin_slot() {
    // The pin slides 20 mm along the slot, then the part turns around the pin where it is now.
    let motions = Motion::pin_slot(&PLACE, Vec3::Z, Vec3::X).unwrap();
    near(driven(motions, &[20.0, FRAC_PI_2], POINT), v(30.0, 3.0, 5.0));
}

#[test]
fn planar() {
    let motions = Motion::planar(&PLACE, Vec3::Z, Vec3::X).unwrap();
    near(driven(motions, &[1.0, 2.0, FRAC_PI_2], POINT), v(11.0, 5.0, 5.0));
    refused(Motion::planar(&PLACE, Vec3::Z, v(1.0, 0.0, 1.0)), "right angle");
}

#[test]
fn ball() {
    let ball = || Motion::ball(&PLACE, Vec3::Z, Vec3::X).unwrap();
    // The point lies on the yaw axis: only the pitch and the third axis, which is y, move it.
    near(driven(ball(), &[FRAC_PI_2, 0.0, 0.0], POINT), v(10.0, 3.0, 5.0));
    near(driven(ball(), &[0.0, FRAC_PI_2, 0.0], POINT), v(13.0, 0.0, 5.0));
    near(driven(ball(), &[0.0, 0.0, FRAC_PI_2], POINT), v(10.0, 0.0, 2.0));
    // Yaw turns the third axis from y to z, pitch leaves it there: x goes to y by the third one, to z by yaw.
    near(driven(ball(), &[0.0, FRAC_PI_2, -FRAC_PI_2], POINT), v(10.0, -3.0, 5.0));
    near(driven(ball(), &[FRAC_PI_2, FRAC_PI_2, -FRAC_PI_2], POINT), v(13.0, 0.0, 5.0));
}

#[test]
fn limits() {
    let places = [Matrix::IDENTITY; 2];
    let drive = |value: f64| {
        let [hinge] = Motion::revolute(&PLACE, Vec3::Z).unwrap()[..] else { panic!() };
        let hinge = Motion { value, low: Some(0.0), high: Some(FRAC_PI_2), home: Some(1.0), ..hinge };
        Joint::as_built([0, 1], places, vec![hinge]).unwrap()
    };
    assert!(poses(&places, &[0], &[drive(0.0)]).is_ok());
    assert!(poses(&places, &[0], &[drive(FRAC_PI_2)]).is_ok());
    refused(poses(&places, &[0], &[drive(-0.1)]), "parts 0 and 1: a turn of -5.7");
    refused(poses(&places, &[0], &[drive(PI)]), "above the limit of 90°");
    refused(poses(&places, &[0], &[drive(f64::NAN)]), "cannot turn by NaN");
    // Let go, it is back within its limits.
    assert_eq!(drive(PI).at_home(), drive(1.0));
}
