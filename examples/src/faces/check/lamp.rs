// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A signal lamp on a post: green when the check found nothing, red when it found something.

use crate::draw::rod;
use crate::{Look, Stage};
use echoes_kernel::{Result, Vec3, solid::sphere};

pub(super) fn lamp(stage: &mut Stage, name: &str, foot: Vec3, size: f64, sound: bool) -> Result<()> {
    let post = rod(&mut stage.shapes, foot, foot + Vec3::Z * (2.0 * size), size * 0.3)?;
    let glass = sphere(&mut stage.shapes, foot + Vec3::Z * (2.0 * size + 0.8 * size), size)?;
    stage.show(format!("{name}: post"), Look::Black, post)?;
    let (word, look) = if sound { ("green", Look::Green) } else { ("red", Look::Red) };
    stage.show(format!("{name}: {word} lamp"), look, glass)
}
