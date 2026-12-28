// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines that reach the axis.

use crate::{judged::compare, ours, whole};
use body::Shapes;

#[test]
fn axis() {
    compare("revolve_axis", |case| {
        let mut shapes = Shapes::default();
        let body = whole(&mut shapes, case, true)?;
        ours::body(&shapes, &body)
    });
}
