// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Mould around a part.

mod chess_pawn;
mod gear_shrink;
mod grip_pad;
mod soap_bar;

use crate::Example;
use crate::Stage;
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3,
    mould::{Parting, parting},
    moved, topology, turn,
};
use std::f64::consts::PI;

pub(super) const ABOUT: &str = "Finds the line along which the two halves of a mould meet on a part, divides a block \
                                around the part into those halves, and makes the mould larger by the shrinkage of the \
                                material.";

pub(super) const EXAMPLES: &[Example] =
    &[chess_pawn::EXAMPLE, grip_pad::EXAMPLE, gear_shrink::EXAMPLE, soap_bar::EXAMPLE];

/// The parting of a part that comes out upwards and downwards.
pub(super) fn upwards(stage: &mut Stage, part: &Body) -> Result<Parting> {
    let faces = topology(&stage.shapes, part)?;
    parting(&mut stage.shapes, part, &faces, Vec3::Z, false)
}

/// The upper half of a mould turned over, so that its cavity looks up, and moved by `way`. The parting plane at the
/// height 0 stays where it is.
pub(super) fn turned_over(shapes: &mut Shapes, half: &Body, way: Vec3) -> Result<Body> {
    let over = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, PI)?;
    let half = moved(shapes, half, &over)?;
    moved(shapes, &half, &Matrix { origin: way, ..Matrix::IDENTITY })
}

/// A body at another place.
pub(super) fn shifted(shapes: &mut Shapes, body: &Body, way: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: way, ..Matrix::IDENTITY })
}
