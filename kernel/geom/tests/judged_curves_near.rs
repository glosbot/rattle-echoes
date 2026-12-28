// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where two curves are nearest, and all places where their distance is stationary, against
//! `cases/judged/curves_near.txt`.

mod curves_near_shapes;
#[path = "../../cases/judged.rs"]
mod judged;

#[test]
fn curves_near() {
    judged::compare("curves_near", curves_near_shapes::ours);
}
