// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The seam: the one line on which the sign is cut into two halves, so that each fits on a sheet of 5 by 10 feet.
//!
//! Back panel, panel base, top design and wall are all cut on the same line. The user chooses how it runs:
//!
//! - `custom`: over the nodes that were chosen by hand when the sign was drawn, see `plan`
//! - `jagged`: over nodes that are searched for, see `search`
//! - `vertical`, `horizontal`: straight through the middle

mod beside;
mod cut;
mod halves;
mod search;

pub use beside::beside;
#[cfg(test)]
pub use halves::Half;
pub use halves::{SHEET, Seam};
