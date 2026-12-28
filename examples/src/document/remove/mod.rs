// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Take a body out of the design.

mod arch_bridge;
mod bell_casting;
mod case_dummies;

use crate::Example;

pub(super) const ABOUT: &str = "Takes a body or a whole component out of the design from this step on. The steps before it \
                                keep it, so what was made with its help stays as it is.";

pub(super) const EXAMPLES: &[Example] = &[arch_bridge::EXAMPLE, case_dummies::EXAMPLE, bell_casting::EXAMPLE];
