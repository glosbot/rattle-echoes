// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages with thickness and offsets of the smooth surface, against OpenCascade and OpenSCAD. The parameters stand in
//! `cases/judges/ops/forms_thick.py`.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Wall, surface_offset, thicken};
use judging::{cage, smoothed};

#[test]
fn forms_thick() {
    judged::compare("forms_thick", |case| {
        let before = cage(case)?;
        let distance = case.number("distance");
        let after = match case.word("how") {
            "thicken" => {
                let wall = match case.word("wall") {
                    "smooth" => Wall::Smooth,
                    "sharp" => Wall::Sharp,
                    "open" => Wall::Open,
                    other => panic!("{other}"),
                };
                thicken(&before, distance, wall)?.cage
            }
            "offset" => surface_offset(&before, distance)?,
            other => panic!("{other}"),
        };
        smoothed(&after)
    });
}
