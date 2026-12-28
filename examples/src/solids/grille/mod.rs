// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Field of openings.

mod air_cleaner;
mod fan_guard;
mod floor_drain;
mod loudspeaker;

use crate::Example;
use echoes_kernel::{Frame, Vec3};

pub(super) const ABOUT: &str = "Cuts many equal openings into a wall, only where each one lies wholly inside an outline \
                                with a margin. The openings can be round, square, six-sided or slots, in rows that may \
                                be shifted or turned.";

pub(super) const EXAMPLES: &[Example] =
    &[loudspeaker::EXAMPLE, fan_guard::EXAMPLE, air_cleaner::EXAMPLE, floor_drain::EXAMPLE];

/// An upright plane that faces the front, -y: its x is that of space and its y points up.
pub(super) fn facing(origin: Vec3) -> Frame {
    Frame { origin, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}
