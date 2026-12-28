// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Middle line of an area.

mod cold_plate;
mod house_roof;
mod maple_leaf;

use crate::Example;
use echoes_kernel::{Vec3, sketch::Border};

pub(super) const ABOUT: &str = "Finds the middle line of a flat area: all places that are equally far from two sides, \
                                around holes too. For an outline of straight lines it also gives the roof that rises \
                                equally steeply from every side.";

pub(super) const EXAMPLES: &[Example] = &[house_roof::EXAMPLE, maple_leaf::EXAMPLE, cold_plate::EXAMPLE];

/// How far the nearest place of the border is: a second way to get the radius of the middle line.
fn to_border(borders: &[Border], point: Vec3) -> f64 {
    let pieces = borders.iter().flatten();
    pieces.map(|(_, piece)| (piece.curve.point(piece.nearest(point)) - point).length()).fold(f64::MAX, f64::min)
}
