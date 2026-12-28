// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Rest: flat place on a round body.

mod pipe_seat;
mod pulley_shaft;
mod tool_handle;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a flat place with any outline on a curved wall: it cuts away what stands above the \
                                plane and fills what lies below it. On a thin wall the flat place keeps the thickness \
                                of the wall.";

pub(super) const EXAMPLES: &[Example] = &[pulley_shaft::EXAMPLE, tool_handle::EXAMPLE, pipe_seat::EXAMPLE];
