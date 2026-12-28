// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parts of a turn, holes and refusals.

use crate::{judged::compare, ours, whole};
use body::Shapes;

#[test]
fn angle() {
    compare("revolve_angle", |case| {
        let mut shapes = Shapes::default();
        let body = whole(&mut shapes, case, true)?;
        ours::body(&shapes, &body)
    });
}
