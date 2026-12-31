// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Punches and pressed forms.

mod cabinet_door;
mod speaker_grille;
mod ventilated_cover;

use crate::Example;

pub(super) const ABOUT: &str = "A punching machine cuts holes of common shapes, one by one or in rows, and presses \
                                louvres, beads, domes, bridges, dimples and collars into the flat sheet before it is bent.";

pub(super) const EXAMPLES: &[Example] = &[cabinet_door::EXAMPLE, speaker_grille::EXAMPLE, ventilated_cover::EXAMPLE];
