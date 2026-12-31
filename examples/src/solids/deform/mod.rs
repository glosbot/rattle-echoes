// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Change the shape of a whole body.

mod clamp;
mod fan;
mod gate;
mod pot;
mod rods;
mod seat;

use crate::Example;

pub(super) const ABOUT: &str = "Changes the shape of a finished body as a whole: bends it around an axis, twists it, makes \
                                it narrower or longer between two heights, pulls it with a net of points, or lays it \
                                around a face. Flat and round faces stay exact where that is possible; the others keep \
                                within a distance that is asked for.";

pub(super) const EXAMPLES: &[Example] =
    &[clamp::EXAMPLE, gate::EXAMPLE, rods::EXAMPLE, fan::EXAMPLE, seat::EXAMPLE, pot::EXAMPLE];
