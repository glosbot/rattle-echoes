// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One face out of several on the same surface.

mod gable;
mod pipe_spool;
mod tray;

use crate::Example;

pub(super) const ABOUT: &str = "Joining and cutting leave one face where several lay on the same plane or cylinder and \
                                touched, so no lines are left where the pieces met. Nobody has to ask for it.";

pub(super) const EXAMPLES: &[Example] = &[gable::EXAMPLE, pipe_spool::EXAMPLE, tray::EXAMPLE];
