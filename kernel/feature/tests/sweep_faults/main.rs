// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sweeps, pipes and threads that were refused although they are sound, that ended the program, or that took minutes.
//! Expected sizes come from formulas: the area of an outline times the way of its centre (Pappus), or a sum beside it.

#[path = "../sweeps/shapes.rs"]
mod shapes;

mod digits;
mod inputs;
#[path = "../../../cases/judged.rs"]
mod judged;
mod judged_cases;
#[path = "../../../cases/ours.rs"]
mod ours;
mod random;
mod speed;
