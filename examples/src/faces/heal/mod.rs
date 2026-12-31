// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Repair a damaged body from a file.

mod bearing;
mod damage;
mod gasket;
mod plate;
mod pump;

use crate::Example;

pub(super) const ABOUT: &str = "Repairs a body that came from a file in pieces that do not fit together. It puts the \
                                sides of outlines in order, closes gaps and lost seams, turns faces that look the wrong \
                                way, takes out faces and edges that are too small and takes apart outlines that cross. \
                                Nothing moves farther than the reach that is allowed, and the answer names each fault \
                                with its place and size.";

pub(super) const EXAMPLES: &[Example] = &[bearing::EXAMPLE, pump::EXAMPLE, plate::EXAMPLE, gasket::EXAMPLE];
