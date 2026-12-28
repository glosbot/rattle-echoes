// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sew surfaces together and take them apart.

mod barrow;
mod dinghy;
mod lantern;
mod sheets;

use crate::Example;

pub(super) const ABOUT: &str = "Sews single surfaces along their borders: to a closed solid when no border is left \
                                open, else to one surface body. The other way round it takes single faces out of a body.";

pub(super) const EXAMPLES: &[Example] = &[dinghy::EXAMPLE, barrow::EXAMPLE, lantern::EXAMPLE];
