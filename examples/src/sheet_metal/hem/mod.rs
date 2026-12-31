// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Hem.

mod dustpan;
mod hinge;
mod samples;

use crate::Example;

pub(super) const ABOUT: &str = "A hem turns the edge of a sheet back on itself. It makes the edge stiff and safe to \
                                touch, and a rolled or rope hem holds a pin or a wire.";

pub(super) const EXAMPLES: &[Example] = &[hinge::EXAMPLE, samples::EXAMPLE, dustpan::EXAMPLE];
