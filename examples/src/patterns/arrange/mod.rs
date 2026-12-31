// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Lay parts out on a plate.

mod chair_sheets;
mod laser_plate;
mod parcel_van;

use crate::Example;

pub(super) const ABOUT: &str = "Lays flat parts out on a plate as laser, water jet and router cutting need it. Parts keep \
                                their true outlines: they are turned as allowed, keep a gap to each other and to the \
                                edge, and small ones go into the holes and bays of large ones. Boxes are packed into a \
                                larger box in the same way. What one plate or box does not hold goes on the next one.";

pub(super) const EXAMPLES: &[Example] = &[laser_plate::EXAMPLE, chair_sheets::EXAMPLE, parcel_van::EXAMPLE];
