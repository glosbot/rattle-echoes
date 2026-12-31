// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies with one face around both tips of a turned surface, and balls that are cut by narrow slots only, read from the
//! files that `judge/make_step_tips.py` makes with OpenCascade (`cases/judged/step_tips`).

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod placed;

#[test]
fn step_tips() {
    judged::compare("step_tips", placed::made);
}
