// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a curve and a surface are nearest, and all places where their distance is stationary, against
//! `cases/judged/curves_near_surface.txt`.

mod curves_near_shapes;
#[path = "../../cases/judged.rs"]
mod judged;

#[test]
fn curves_near_surface() {
    judged::compare("curves_near_surface", curves_near_shapes::ours);
}
