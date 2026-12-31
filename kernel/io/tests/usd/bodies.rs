// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The bodies that `cases/judges/ops/files-2_usd.py` names, and their places.

use body::{Body, Shapes, cut};
use feature::{Axis, End, Extrude, Wedge, cone, cuboid, extrude, mirror, moved, sphere, torus, turn, twisted_wedge};
use geom::{Curve, Frame, Segment};
use num::{Matrix, Result, Vec3};
use std::f64::consts::PI;

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A block with a corner at the origin.
pub fn block(shapes: &mut Shapes, size: [f64; 3]) -> Result<Body> {
    let [x, y, z] = size;
    cuboid(shapes, &Frame { origin: v(x, y, z) / 2.0, ..Frame::WORLD }, v(x, y, z))
}

/// A body by its name and sizes, moved by `at`.
pub fn one(shapes: &mut Shapes, shape: &str, s: &[f64], at: Vec3) -> Result<Body> {
    let body = match shape {
        "block" => block(shapes, [s[0], s[1], s[2]])?,
        "holed" => {
            let plate = block(shapes, [s[0], s[1], s[2]])?;
            let end = |z| End { centre: v(s[4], s[5], z), radius: s[3] };
            let drill = cone(shapes, end(-1.0), end(s[2] + 1.0))?;
            cut(shapes, &plate, &[&drill])?
        }
        "cone" => {
            let end = |z, radius| End { centre: v(0.0, 0.0, z), radius };
            cone(shapes, end(0.0, s[0]), end(s[2], s[1]))?
        }
        "ball" => sphere(shapes, Vec3::ZERO, s[0])?,
        "ring" => torus(shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, s[0], s[1])?,
        "hollow" => {
            let outside = block(shapes, [s[0], s[1], s[2]])?;
            let inside = sphere(shapes, v(s[0] / 2.0, s[1] / 2.0, s[2] / 2.0), s[3])?;
            cut(shapes, &outside, &[&inside])?
        }
        "step" => {
            let [a, b, c, d, e] = [s[0], s[1], s[2], s[3], s[4]];
            let corners = [[0.0, 0.0], [a, 0.0], [a, c], [d, c], [d, c + e], [0.0, c + e]];
            let side = |i: usize| {
                let [from, to] = [corners[i], corners[(i + 1) % 6]].map(|[x, y]| v(x, y, 0.0));
                let curve = Curve::Line { origin: from, direction: (to - from).unit().unwrap() };
                (i as u32, Segment { curve, start: 0.0, end: (to - from).length() })
            };
            let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
            let borders = [(0..6).map(side).collect()];
            extrude(shapes, &Extrude { place, borders: &borders, start: 0.0, end: -b, taper: [0.0; 2], solid: true })?
        }
        "twisted" => {
            let size = Wedge { bottom: [s[0]; 2], top: [s[0]; 2], shift: [0.0; 2], height: s[1] };
            twisted_wedge(shapes, &Frame::WORLD, &size, s[2].to_radians())?
        }
        "half_tube" => {
            let arc = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: s[0] }, start: 0.0, end: PI };
            let (place, borders) = (Frame::WORLD, [vec![(0, arc)]]);
            extrude(
                shapes,
                &Extrude { place, borders: &borders, start: 0.0, end: s[1], taper: [0.0; 2], solid: false },
            )?
        }
        other => panic!("there is no body {other}"),
    };
    stand(shapes, &body, &Matrix { origin: at, ..Matrix::IDENTITY })
}

/// The matrix of a row of `places`: from the body outwards a scale, a mirror, a tilt about x, a turn about z, a move.
pub fn place(row: &[f64]) -> Matrix {
    let axis = |direction| Axis { origin: Vec3::ZERO, direction };
    let size = Matrix { x: Vec3::X * row[6], y: Vec3::Y * row[6], z: Vec3::Z * row[6], origin: Vec3::ZERO };
    let side = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let mirrored = if row[5] == 1.0 { mirror(&side).unwrap() } else { Matrix::IDENTITY };
    let tilted = turn(&axis(Vec3::X), row[3].to_radians()).unwrap();
    let turned = turn(&axis(Vec3::Z), row[4].to_radians()).unwrap();
    size.then(&mirrored)
        .then(&tilted)
        .then(&turned)
        .then(&Matrix { origin: v(row[0], row[1], row[2]), ..Matrix::IDENTITY })
}

/// The body at a place.
pub fn stand(shapes: &mut Shapes, body: &Body, place: &Matrix) -> Result<Body> {
    moved(shapes, body, place)
}
