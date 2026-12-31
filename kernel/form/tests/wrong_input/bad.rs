// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages that are good and bad ones to try the operations with.

use form::{Cage, cuboid, sheet};
use geom::Frame;
use num::{Result, Vec3};

pub fn done<T>(result: Result<T>) -> Result<()> {
    result.map(drop)
}

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub const NAN: f64 = f64::NAN;
pub const INF: f64 = f64::INFINITY;
pub const NO: u32 = 4_000_000_000;

/// A closed cube of 10 mm with one face on each side.
pub fn cube() -> Cage {
    cuboid(v(0.0, 0.0, 0.0), v(10.0, 10.0, 10.0), [1; 3]).unwrap()
}

/// An open sheet of 3 by 3 quads; points 0 to 15, faces 0 to 8.
pub fn plate() -> Cage {
    sheet(&Frame::WORLD, [30.0, 30.0], [3, 3]).unwrap()
}

/// A cage as it is given, without a check.
pub fn raw(points: Vec<Vec3>, faces: Vec<Vec<u32>>) -> Cage {
    Cage { points, faces, ..Cage::default() }
}

fn square() -> Vec<Vec3> {
    vec![v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(1.0, 1.0, 0.0), v(0.0, 1.0, 0.0)]
}

/// Faces that name points which are not there.
pub fn missing_point() -> Cage {
    raw(square(), vec![vec![0, 1, 2, NO]])
}

pub fn empty() -> Cage {
    Cage::default()
}

pub fn no_corners() -> Cage {
    raw(square(), vec![vec![]])
}

pub fn not_a_number() -> Cage {
    let mut cage = cube();
    cage.points[3].x = NAN;
    cage
}

pub fn huge() -> Cage {
    let mut cage = cube();
    cage.points.iter_mut().for_each(|p| *p = *p * 1e300);
    cage
}

pub fn three_faces_on_an_edge() -> Cage {
    let mut points = square();
    points.extend([v(0.0, 0.0, 1.0), v(1.0, 0.0, 1.0)]);
    raw(points, vec![vec![0, 1, 2, 3], vec![1, 0, 4, 5], vec![0, 1, 5, 4]])
}

/// The frame of the world moved to a place.
pub fn at(origin: Vec3) -> Frame {
    Frame { origin, ..Frame::WORLD }
}
