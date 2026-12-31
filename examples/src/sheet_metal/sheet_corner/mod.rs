// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Corners and rips.

mod feed_chute;
mod junction_box;
mod sensor_bracket;

use crate::Example;

pub(super) const ABOUT: &str = "Closes or overlaps the corner between two walls, rips a thin-walled body open along an edge, a face or \
                               between two points, and rounds or bevels the corners of a sheet.";

pub(super) const EXAMPLES: &[Example] = &[junction_box::EXAMPLE, feed_chute::EXAMPLE, sensor_bracket::EXAMPLE];
