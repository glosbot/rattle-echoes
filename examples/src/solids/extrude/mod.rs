// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Extrude.

mod cafe_sign;
mod machine_frame;
mod pavilion;
mod sandcastle;
mod twisted_gears;
mod twisted_tower;
mod twisted_vase;
mod wall_lamp;

use crate::Example;
use echoes_kernel::{
    Frame,
    solid::{Extrusion, Start, Until},
};

pub(super) const ABOUT: &str = "Pushes a flat outline along a direction and makes a body of it: to a distance, up to a face \
                                or another body, straight or with leaning sides.";

pub(super) const EXAMPLES: &[Example] = &[
    machine_frame::EXAMPLE,
    sandcastle::EXAMPLE,
    cafe_sign::EXAMPLE,
    pavilion::EXAMPLE,
    wall_lamp::EXAMPLE,
    twisted_gears::EXAMPLE,
    twisted_vase::EXAMPLE,
    twisted_tower::EXAMPLE,
];

/// An extrusion that says nothing yet. The designs name only what is different from it.
const PLAIN: Extrusion = Extrusion {
    place: Frame::WORLD,
    areas: &[],
    direction: None,
    start: Start::At(0.0),
    ends: [None, None],
    taper: [0.0; 2],
    single: &[],
    thin: None,
    solid: true,
    closes: false,
};

/// To one side only, this far.
fn up<'a>(height: f64) -> [Option<Until<'a>>; 2] {
    [None, Some(Until::At(height))]
}
