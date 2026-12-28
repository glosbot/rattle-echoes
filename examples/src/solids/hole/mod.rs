// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Hole.

mod gear_cover;
mod manifold;
mod pipe_tee;
mod spray_pipe;

use crate::Example;

pub(super) const ABOUT: &str = "Makes holes as a drill does: through everything, to a depth, or up to a face, with room \
                                for the head of a screw and with the sizes of the standards.";

pub(super) const EXAMPLES: &[Example] =
    &[manifold::EXAMPLE, gear_cover::EXAMPLE, spray_pipe::EXAMPLE, pipe_tee::EXAMPLE];
