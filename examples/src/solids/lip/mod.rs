// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Lip and groove.

mod oval_tin;
mod sealed_case;
mod sensor_shell;
mod shared;

use crate::Example;

pub(super) const ABOUT: &str = "Raises a narrow strip, the lip, along the rim of one half of a housing and sinks a \
                                matching groove into the other, with as much room between them as is asked for. The \
                                two halves then close without sliding sideways and without a straight gap.";

pub(super) const EXAMPLES: &[Example] = &[sensor_shell::EXAMPLE, oval_tin::EXAMPLE, sealed_case::EXAMPLE];
