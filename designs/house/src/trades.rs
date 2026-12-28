// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The order of the work.

use crate::kit::House;
use crate::{baths, frame, ground, kitchen, openings, outside, roof, rooms, skin, trusses};
use echoes_kernel::Result;

/// The name of some work, and what does it.
pub type Trade = (&'static str, fn(&mut House) -> Result<()>);

/// All work, from the ground up.
pub const TRADES: [Trade; 16] = [
    ("foundation", ground::build),
    ("walls", frame::build),
    ("plasterboard", skin::drywall),
    ("floors", rooms::floors),
    ("windows and doors", openings::build),
    ("kitchen", kitchen::build),
    ("baths and laundry", baths::build),
    ("chimney", rooms::chimney),
    ("furniture", rooms::furniture),
    ("trusses", trusses::build),
    ("roof", roof::cover),
    ("siding and stones", skin::siding),
    ("gables and eaves", roof::edges),
    ("porch", outside::porch),
    ("ground", outside::ground),
    ("plants", outside::plants),
];
