// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies turned back into cages against OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_from_body.py`.
// The reader finds the cases by CARGO_MANIFEST_DIR. `kernel/build.py` gives that only to tests that name it.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use form::{CageOptions, Division, Faces, Limits, cage_of, smooth_body};
use judging::{cage, smoothed};

#[test]
fn forms_from_body() {
    judged::compare("forms_from_body", |case| {
        let mut shapes = Shapes::default();
        let limits = Limits { distance: 5e-5, angle: 0.05_f64.to_radians() };
        let (body, _) = smooth_body(&mut shapes, &cage(case)?, Faces::Each, &limits)?;
        let options = CageOptions {
            division: Division::Steps(case.number("steps") as u32),
            crease_angle: case.number("angle").to_radians(),
        };
        smoothed(&cage_of(&shapes, &body, &options)?.cage)
    });
}
