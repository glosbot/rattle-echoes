// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Other form of the same body.

mod ball_tank;
mod gaiter;
mod pawn;
mod valve;

use crate::Example;
use echoes_kernel::{Body, Matrix, Result, Shapes, Vec3, convert, file::exact, measure, moved, surface::thicken};

pub(super) const ABOUT: &str = "Gives a body other faces and other surfaces without moving its skin: faces divided by \
                                angle, by area, in rows, where they close or fold; all faces as splines or as Bezier \
                                patches; and planes, cylinders, cones, balls and rings found again in splines.";

pub(super) const EXAMPLES: &[Example] = &[ball_tank::EXAMPLE, valve::EXAMPLE, pawn::EXAMPLE, gaiter::EXAMPLE];

/// Some faces of a body as a surface body.
fn alone(shapes: &mut Shapes, body: &exact::Body, faces: &[usize]) -> Result<Body> {
    let mut sheet = body.clone();
    sheet.faces = faces.iter().map(|&face| body.faces[face].clone()).collect();
    sheet.shells = vec![exact::Shell { closed: false, faces: (0..faces.len() as u32).collect() }];
    sheet.solid = false;
    convert::body(shapes, &sheet)
}

/// One face as a plate below the skin. It is moved off the point `from` by a length.
fn plate(shapes: &mut Shapes, body: &exact::Body, face: usize, thickness: f64, from: Vec3, by: f64) -> Result<Body> {
    let sheet = alone(shapes, body, &[face])?;
    let away = (measure(shapes, &sheet)?.centre - from).unit().unwrap_or(Vec3::Z);
    let solid = thicken(shapes, &sheet, -thickness, false)?;
    shifted(shapes, &solid, away * by)
}

fn shifted(shapes: &mut Shapes, body: &Body, by: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
