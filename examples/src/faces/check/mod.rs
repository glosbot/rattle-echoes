// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Is a body valid.

mod heat_sink;
mod inspection;
mod lamp;
mod toolbox;

use crate::Example;

pub(super) const ABOUT: &str = "Looks whether a body is sound: whether it is closed, with two faces at every edge, and \
                                whether its edges lie where its faces and triangles are.";

pub(super) const EXAMPLES: &[Example] = &[toolbox::EXAMPLE, inspection::EXAMPLE, heat_sink::EXAMPLE];
