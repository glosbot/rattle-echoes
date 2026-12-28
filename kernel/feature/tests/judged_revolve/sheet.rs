// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Open outlines and surface bodies.

use crate::{judged::compare, ours, whole};
use body::Shapes;

#[test]
fn sheet() {
    compare("revolve_sheet", |case| {
        let mut shapes = Shapes::default();
        let body = whole(&mut shapes, case, false)?;
        ours::body(&shapes, &body)
    });
}
