// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Smooth bodies against OpenCascade and OpenSCAD. What the parameters mean stands in `cases/judges/ops/forms.py`.
// The reader finds the cases by CARGO_MANIFEST_DIR. `kernel/build.py` gives that only to tests that name it.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use judging::{cage, smoothed};

#[test]
fn forms() {
    judged::compare("forms", |case| smoothed(&cage(case)?));
}
