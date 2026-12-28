// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Offsets against OpenCascade and OpenSCAD: the cases `kernel/cases/judged/sketch-offset.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
mod offset_rows;
#[path = "../../cases/ours.rs"]
mod ours;

use offset_rows::{OUTSIDE, corners, drawn, ellipse, raised, within};
use sketch::{Drawing, offset_with};

#[test]
fn outlines() {
    judged::compare("sketch-offset", |case| {
        let mut drawing = Drawing::default();
        let old = if case.name.starts_with("ellipse") {
            ellipse(&mut drawing, case.list("ellipse").try_into().expect("four numbers"))
        } else {
            drawn(&mut drawing, &case.rows("outline"), true)
        };
        let new = offset_with(&mut drawing, &old, OUTSIDE, case.number("d"), corners(case))?;
        raised(&within(&drawing, &new)?)
    });
}
