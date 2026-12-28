// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Loose faces of things that are turned: rings, walls of cylinders and cones, and plates cut from them.

use crate::draw::{level, line};
use echoes_kernel::{
    Matrix, Result, Vec3,
    curve::{Curve, Segment},
    file::faces::Piece,
    surface::Surface,
};
use std::f64::consts::{PI, TAU};

/// The move of an explanation that stands behind the finished thing: made smaller, so that the thing stays the largest.
pub(super) fn aside(share: f64, origin: Vec3) -> Matrix {
    Matrix { x: Vec3::X * share, y: Vec3::Y * share, z: Vec3::Z * share, origin }
}

/// A piece of the circle around the z axis at a height, from one angle to another.
pub(super) fn arc(z: f64, radius: f64, from: f64, to: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: level(z), radius }, start: from, end: to }
}

/// A flat round face at a height: a disc, or a ring when the inner radius is above 0.
pub(super) fn flat(z: f64, outer: f64, inner: f64) -> Piece {
    let mut borders = vec![vec![arc(z, outer, 0.0, TAU)]];
    if inner > 0.0 {
        borders.push(vec![arc(z, inner, TAU, 0.0)]);
    }
    Piece { surface: Surface::Plane { frame: level(z) }, borders }
}

/// The wall between two circles, the lower one first: a cylinder, or a cone when the radii differ.
fn surface(low: (f64, f64), high: (f64, f64)) -> Surface {
    let frame = level(low.1);
    if low.0 == high.0 {
        return Surface::Cylinder { frame, radius: low.0 };
    }
    Surface::Cone { frame, radius: low.0, half_angle: ((high.0 - low.0) / (high.1 - low.1)).atan() }
}

/// A whole wall between two circles, each given by radius and height.
pub(super) fn wall(a: (f64, f64), b: (f64, f64)) -> Piece {
    let (low, high) = if a.1 < b.1 { (a, b) } else { (b, a) };
    let borders = vec![vec![arc(low.1, low.0, 0.0, TAU)], vec![arc(high.1, high.0, TAU, 0.0)]];
    Piece { surface: surface(low, high), borders }
}

/// The part of such a wall between two angles, with four edges.
pub(super) fn plate(low: (f64, f64), high: (f64, f64), from: f64, to: f64) -> Result<Piece> {
    let at = |(r, z): (f64, f64), angle: f64| Vec3::new(r * angle.cos(), r * angle.sin(), z);
    let border = vec![
        arc(low.1, low.0, from, to),
        line(at(low, to), at(high, to))?,
        arc(high.1, high.0, to, from),
        line(at(high, from), at(low, from))?,
    ];
    Ok(Piece { surface: surface(low, high), borders: vec![border] })
}

/// The faces of a turned skin from a line in radius and height that begins and ends on the axis.
pub(super) fn faces(profile: &[(f64, f64)]) -> Vec<Piece> {
    profile
        .windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            if a.1 == b.1 { flat(a.1, a.0.max(b.0), a.0.min(b.0)) } else { wall(a, b) }
        })
        .collect()
}

/// The room inside such a skin: a slice of a cone from every piece of the line.
pub(super) fn room(profile: &[(f64, f64)]) -> f64 {
    let slices = profile.windows(2).map(|pair| {
        let ((r, z), (s, up)) = (pair[0], pair[1]);
        (up - z) * (r * r + r * s + s * s)
    });
    (PI / 3.0 * slices.sum::<f64>()).abs()
}
