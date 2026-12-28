// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Loft through outlines.

mod boat_parts;
mod perfume;
mod range_hood;
mod sailing_boat;
mod trophy;

use crate::Example;

pub(super) const ABOUT: &str = "Lays a smooth or straight skin through outlines in a row and makes a body or a surface \
                                of it: a hull, a sail, a duct from square to round, a twisted ring.";

pub(super) const EXAMPLES: &[Example] =
    &[sailing_boat::EXAMPLE, range_hood::EXAMPLE, trophy::EXAMPLE, perfume::EXAMPLE];
