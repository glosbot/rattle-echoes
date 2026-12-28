// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Screw boss.

mod battery_cover;
mod remote_control;
mod sensor_box;
mod shared;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a screw boss: a post for a screw with ribs, a rounded foot and holes. It can \
                                make both halves of a screwed joint at once, with a collar on one that centres in a \
                                recess of the other.";

pub(super) const EXAMPLES: &[Example] = &[remote_control::EXAMPLE, sensor_box::EXAMPLE, battery_cover::EXAMPLE];
