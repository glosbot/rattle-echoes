// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pattern along a path.

mod bucket_elevator;
mod garden_fence;
mod toy_railway;

use crate::Example;

pub(super) const ABOUT: &str = "Repeats a body along a curve or a chain of edges, with the copies either turning \
                                with the path or keeping the direction of the original.";

pub(super) const EXAMPLES: &[Example] = &[toy_railway::EXAMPLE, bucket_elevator::EXAMPLE, garden_fence::EXAMPLE];
