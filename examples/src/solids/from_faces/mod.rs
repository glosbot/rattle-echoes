// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Body from curved faces.

mod flask;
mod heights_seat;
mod housing;
mod lamp;
mod pendant;
mod tank;
mod turned;
mod valve;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a body from single faces, each a piece of a plane or a curved surface with its \
                                borders: from the faces of a file, or from loose faces that are sewn together.";

pub(super) const EXAMPLES: &[Example] = &[
    flask::EXAMPLE,
    tank::EXAMPLE,
    lamp::EXAMPLE,
    housing::EXAMPLE,
    heights_seat::EXAMPLE,
    pendant::EXAMPLE,
    valve::EXAMPLE,
];
