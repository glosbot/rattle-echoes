// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Move and turn faces.

mod console;
mod crank;
mod wedge;

use crate::faces::history::pick::only;
use crate::{Example, Look, Stage};
use echoes_kernel::{Body, Matrix, Result, Vec3, moved, topology};

pub(super) const ABOUT: &str = "Shifts and turns faces of a finished body. One face alone tilts a wall; all faces of a \
                                hole, a slot or a boss move it as a whole. The neighbours stretch or shorten to stay \
                                closed.";

pub(super) const EXAMPLES: &[Example] = &[wedge::EXAMPLE, crank::EXAMPLE, console::EXAMPLE];

/// Shows a body at a place as two sheets: the faces that were moved in their own colour, and all others.
fn paint(stage: &mut Stage, name: &str, body: &Body, moved_ones: &[u32], looks: [Look; 2], by: Vec3) -> Result<()> {
    let own = topology(&stage.shapes, body)?;
    let rest: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !moved_ones.contains(face)).collect();
    let shift = Matrix { origin: by, ..Matrix::IDENTITY };
    for (faces, what, look) in [(moved_ones, "moved faces", looks[0]), (&rest[..], "other faces", looks[1])] {
        let sheet = only(body, &own, faces)?;
        let sheet = moved(&mut stage.shapes, &sheet, &shift)?;
        stage.show(format!("{name}: {what}"), look, sheet)?;
    }
    Ok(())
}
