// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Threads: their published sizes, and the bodies with them.
//!
//! `find` gives a size by its name, `Size::made` the diameters within a class. `cut` cuts a thread into a pin or a hole,
//! `rod` makes a rod of it, `shown` only writes it down, and `mark` keeps all of
//! that as data beside a body whose wall stays smooth. Every flank, crest and ground is the surface that a straight
//! line or an arc leaves behind when it winds around the axis: cylinders and cones where they fit, otherwise splines
//! that follow it within 1e-7 mm.
//!
//! **The numbers were not checked against the standards themselves.** They come from formulas and published charts, and
//! for ISO metric and UN threads in part from memory. `tests/thread_sizes_*.rs` compares single rows with charts, and
//! the comment of each table in `sizes` says what nobody has confirmed. Least certain are `TD1` of G 1/16, the gauge
//! lengths of R threads, and class 7e of Tr 90x12. Look a size up before you make something that has to fit.
//!
//! Missing: threads of bottles, UN and UNS threads with constant pitch, limits for buttress, round, square and R
//! threads, and for Tr threads above 90 mm or with several starts.

mod cutting;
mod marked;
mod profile;
mod screw;
mod shown;
mod size;
mod sizes;

pub use cutting::{Finish, Thread, cut, rod};
pub use marked::{Marked, Picture, mark};
pub use shown::{Shown, shown};
pub use size::{Family, Fit, Limits, Shape, Side, Size, Tip};
pub use sizes::{find, gauge, sizes};
