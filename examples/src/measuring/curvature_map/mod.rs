// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Quality of a surface.

mod elbow;
mod housing;
mod knob_mould;
mod speakers;

use crate::{Example, Look, Stage};
use echoes_kernel::{Body, Matrix, Mesh, Result, Vec3, moved};

pub(super) const ABOUT: &str = "Reads a value in every place of a body and shows it in colours: how much a face leans, how \
                                it bends, how thick the wall behind it is, what a tool can reach, and how smoothly \
                                two faces go on into each other.";

pub(super) const EXAMPLES: &[Example] = &[housing::EXAMPLE, elbow::EXAMPLE, speakers::EXAMPLE, knob_mould::EXAMPLE];

/// Shows pieces of a skin in their colours, moved aside. A colour in which nothing lies is left out.
fn painted(stage: &mut Stage, pieces: Vec<(String, Look, Body)>, aside: Vec3) -> Result<()> {
    for (name, look, body) in pieces {
        if !body.mesh.triangles.is_empty() {
            let body = moved(&mut stage.shapes, &body, &Matrix { origin: aside, ..Matrix::IDENTITY })?;
            stage.show(name, look, body)?;
        }
    }
    Ok(())
}

/// Several pieces of a skin as one, for one colour.
fn one(pieces: impl IntoIterator<Item = Body>) -> Body {
    let mut mesh = Mesh::default();
    for piece in pieces {
        let before = mesh.points.len() as u32;
        mesh.points.extend(piece.mesh.points);
        mesh.triangles.extend(piece.mesh.triangles.into_iter().map(|corners| corners.map(|i| i + before)));
        mesh.surfaces.extend(piece.mesh.surfaces);
    }
    Body { mesh, solid: false }
}
