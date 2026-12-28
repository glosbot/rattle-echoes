// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Copies on given places.

mod bee_frame;
mod cupcakes;
mod sunflower;

use crate::Example;

pub(super) const ABOUT: &str = "Copies a body to places that are given one by one: on points, into frames that turn \
                                it, on the points of a grid or at random inside an outline, one pattern on each copy \
                                of another, and with a size or an angle that changes from copy to copy.";

pub(super) const EXAMPLES: &[Example] = &[sunflower::EXAMPLE, bee_frame::EXAMPLE, cupcakes::EXAMPLE];
