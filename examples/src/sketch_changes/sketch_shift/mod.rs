// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Move, copy, turn and scale curves.

mod flyer;
mod heart_dishes;
mod sample_fan;
mod tangram_boat;

use crate::Example;
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3,
    sketch::{Drawing, areas, edit, solver::Entity},
    solid::{Extrude, extrude},
};

pub(super) const ABOUT: &str = "Moves and turns curves of a sketch, or draws copies of them that are moved, turned, \
                                mirrored, scaled or stretched.";

pub(super) const EXAMPLES: &[Example] =
    &[tangram_boat::EXAMPLE, flyer::EXAMPLE, sample_fan::EXAMPLE, heart_dishes::EXAMPLE];

/// The matrix that turns around the origin by an angle and then carries the place `from` to the place `to`.
fn carried(from: Vec3, to: Vec3, angle: f64) -> Matrix {
    let turn = edit::turning(Vec3::ZERO, angle);
    Matrix { origin: to - turn.vector(from), ..turn }
}

/// The matrix that stretches by two factors, one along x and one along y, and carries the place `from` to the place
/// `to`. A factor below 0 mirrors.
fn sized(from: Vec3, to: Vec3, [x, y]: [f64; 2]) -> Matrix {
    let still = Matrix { x: Vec3::X * x, y: Vec3::Y * y, ..Matrix::IDENTITY };
    Matrix { origin: to - still.vector(from), ..still }
}

/// Copies of these curves where the matrix puts them: the numbers of the new curves.
fn copied(drawing: &mut Drawing, curves: &[u32], by: &Matrix) -> Result<Vec<u32>> {
    let what: Vec<Entity> = curves.iter().map(|&curve| Entity::Curve(curve as usize)).collect();
    Ok(edit::copy(drawing, &what, by)?.curves.into_iter().map(|(_, new)| new).collect())
}

/// The areas between these curves alone, raised from one height to another in a plane, as one body.
fn raised(
    shapes: &mut Shapes,
    drawing: &Drawing,
    curves: &[u32],
    place: Option<&Frame>,
    [low, high]: [f64; 2],
) -> Result<Body> {
    let only = curves.iter().map(|&curve| drawing.curves[curve as usize].clone()).collect();
    let found = areas(&Drawing { curves: only, ..drawing.clone() })?;
    // An area whose outline is the hole of another one is that hole.
    let holes: Vec<_> = found.iter().flat_map(|area| area.borders[1..].iter().map(|border| border.len())).collect();
    let mut bodies = Vec::new();
    for area in &found {
        if found.len() > 1 && area.borders.len() == 1 && holes.contains(&area.borders[0].len()) {
            continue;
        }
        let place = place.unwrap_or(&area.place);
        let borders = &area.borders;
        let step = Extrude { place: *place, borders, start: low, end: high, taper: [0.0; 2], solid: true };
        bodies.push(extrude(shapes, &step)?);
    }
    crate::draw::together(&bodies)
}
