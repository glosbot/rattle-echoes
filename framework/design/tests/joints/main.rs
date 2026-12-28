// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Planes, axes, joints and poses: cases worked out by hand.

mod joints_kinds;
mod joints_places;
mod joints_planes;
mod joints_poses;

use num::{Fault, Matrix, Result, Vec3};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Moved without a turn.
fn at(x: f64, y: f64, z: f64) -> Matrix {
    Matrix { origin: v(x, y, z), ..Matrix::IDENTITY }
}

#[track_caller]
fn near(got: Vec3, expected: Vec3) {
    assert!((got - expected).length() < 1e-9, "{got:?} instead of {expected:?}");
}

#[track_caller]
fn refused<T: std::fmt::Debug>(got: Result<T>, words: &str) {
    let error = got.unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    assert!(error.text.contains(words), "{error}");
}
