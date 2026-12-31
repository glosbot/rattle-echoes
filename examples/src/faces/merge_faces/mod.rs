// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One face out of several.

mod chisel;
mod gable;
mod pipe_spool;
mod tray;

use crate::Example;

pub(super) const ABOUT: &str = "Joining and cutting leave one face where several lay on the same plane or cylinder and \
                                touched, so no lines are left where the pieces met; nobody has to ask for it. Faces on \
                                different surfaces become one free surface on request, within a tolerance.";

pub(super) const EXAMPLES: &[Example] = &[gable::EXAMPLE, pipe_spool::EXAMPLE, tray::EXAMPLE, chisel::EXAMPLE];
