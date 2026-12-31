// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sharp edges and points against OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_crease.py`.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cage, crease, crease_angle, crease_border, sharp_points, uncrease, unsharp_points};
use judged::Case;
use judging::{cage, pairs, sharpness, smoothed, whole};
use num::Result;

fn edited(case: &Case) -> Result<Cage> {
    let given = cage(case)?;
    let sharp = || sharpness(case.number("sharpness"));
    let which = || whole(&case.list("which"));
    match case.word("how") {
        "crease" => crease(&given, &pairs(case, "pick"), sharp()),
        "uncrease" => uncrease(&given, &pairs(case, "pick")),
        "crease_angle" => Ok(crease_angle(&given, case.number("angle").to_radians(), sharp())?.0),
        "crease_border" => crease_border(&given, &which(), sharp()),
        "sharp_points" => sharp_points(&given, &which(), sharp()),
        "unsharp_points" => unsharp_points(&given, &which()),
        other => panic!("no operation {other}"),
    }
}

#[test]
fn forms_crease() {
    judged::compare("forms_crease", |case| smoothed(&edited(case)?));
}
