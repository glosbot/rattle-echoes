// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lofts and turned bodies that were refused although they are sound, or that took far too long. Each of them is held
//! against a formula or a second way here, and against the two judges in `judged_loft_faults.rs`.

#[path = "loft_faults/cords.rs"]
mod cords;
#[path = "loft_faults/many.rs"]
mod many;
#[path = "loft_faults/rings.rs"]
mod rings;
#[path = "loft_faults/round.rs"]
mod round;
#[path = "skin/shapes.rs"]
#[allow(dead_code)]
mod shapes;
#[path = "loft_faults/splines.rs"]
mod splines;
#[path = "loft_faults/starts.rs"]
mod starts;
#[path = "loft_faults/turned.rs"]
mod turned;
#[path = "loft_faults/ways.rs"]
mod ways;
