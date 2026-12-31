// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Is a body valid.

mod bottle;
mod bracket_slivers;
mod gearbox_cover;
mod heat_sink;
mod inspection;
mod lamp;
mod marks;
mod pipe_run;
mod toolbox;

use crate::Example;

pub(super) const ABOUT: &str = "Looks whether a body is sound: whether it is closed, with two faces at every edge, \
                                whether its edges lie where its faces and triangles are, whether it goes through \
                                itself somewhere, and which faces, edges and borders break the limits of a design \
                                office.";

pub(super) const EXAMPLES: &[Example] = &[
    toolbox::EXAMPLE,
    inspection::EXAMPLE,
    heat_sink::EXAMPLE,
    gearbox_cover::EXAMPLE,
    bottle::EXAMPLE,
    bracket_slivers::EXAMPLE,
    pipe_run::EXAMPLE,
];
