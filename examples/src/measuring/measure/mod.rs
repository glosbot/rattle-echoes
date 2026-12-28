// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Slopes and undercuts of faces.

mod casting;
mod phone_cover;
mod printed_jug;

use crate::{Example, Look, Stage};
use echoes_kernel::{Body, Result, Topology, surface::delete_faces};

pub(super) const ABOUT: &str = "Tells how far every face of a part leans, seen from one direction, and which faces hang \
    over others. So one knows before the mould is made or the printer starts whether the part will come out.";

pub(super) const EXAMPLES: &[Example] = &[casting::EXAMPLE, phone_cover::EXAMPLE, printed_jug::EXAMPLE];

/// Shows some faces of a body as a part of its own, so that they have a colour of their own. No face, no part.
fn paint(
    stage: &mut Stage,
    (body, topology): (&Body, &Topology),
    name: &str,
    look: Look,
    belongs: impl Fn(usize) -> bool,
) -> Result<()> {
    let others: Vec<u32> = (0..topology.faces.len()).filter(|face| !belongs(*face)).map(|face| face as u32).collect();
    if others.len() == topology.faces.len() {
        return Ok(());
    }
    let skin = delete_faces(&mut stage.shapes, body, topology, &others)?;
    stage.show(name, look, skin)
}
