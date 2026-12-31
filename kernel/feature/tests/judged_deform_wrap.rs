// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Wrap against OpenCascade, OpenSCAD and formulas: flat bodies laid around flat, round and free faces.

#[path = "judged_deform_wrap/bases.rs"]
#[allow(dead_code)]
mod bases;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use bases::{base, face_at, has, measured, prisms, relief, vector};
use body::Shapes;
use feature::Seat;
use feature::deform::wrap;
use judged::compare;
use num::Result;

/// The largest distance to the exact shape that is asked for, in millimetres.
const WITHIN: f64 = 1e-5;

#[test]
fn around_faces() {
    compare("deform_wrap", |case| -> Result<judged::Ours> {
        let mut shapes = Shapes::default();
        let onto = base(&mut shapes, case)?;
        let flat = if has(case, "areas") {
            let [from, to] = case.two("z");
            prisms(&mut shapes, case, from, to)?
        } else {
            relief(&mut shapes, case, 1.0)?
        };
        let seat = Seat { point: vector(&case.three("seat")), direction: vector(&case.three("dir")) };
        let face = face_at(&shapes, &onto, seat.point)?;
        let new = wrap(&mut shapes, &flat, &onto, face, &seat, WITHIN)?;
        measured(&shapes, &new.body)
    });
}
