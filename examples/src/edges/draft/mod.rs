// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Slant faces.

mod buckets;
mod casting;
mod door_stop;
mod ice_tray;
mod roof_vent;

use crate::Example;
use echoes_kernel::{
    Body, Result, Shapes, Vec3,
    face::{Around, Draft, Slant, draft},
    topology,
};

pub(super) const ABOUT: &str = "Turns walls of a solid by an angle around a line that stays, so that the part comes out \
                                of its mould. The faces beside them follow.";

pub(super) const EXAMPLES: &[Example] =
    &[ice_tray::EXAMPLE, casting::EXAMPLE, buckets::EXAMPLE, door_stop::EXAMPLE, roof_vent::EXAMPLE];

/// What one draft step does to the faces that are chosen by their centre.
struct Lean<'a> {
    choose: &'a dyn Fn(Vec3) -> bool,
    pull: Vec3,
    around: Around<'a>,
    slant: Slant,
}

/// Slants the faces; walls that go on smoothly from them lean too.
fn lean(shapes: &mut Shapes, body: &Body, step: &Lean) -> Result<Body> {
    let parts = topology(shapes, body)?;
    let faces: Vec<u32> =
        (0..).zip(&parts.faces).filter(|(_, face)| (step.choose)(face.centre)).map(|(number, _)| number).collect();
    let step = Draft { faces: &faces, pull: step.pull, around: step.around, slant: step.slant, tangent: true };
    draft(shapes, body, &parts, &step)
}
