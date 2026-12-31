// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! More points and faces in a cage against OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_divide.py`.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cage, cut_face, cut_faces, divide_all_flat, divide_faces, insert_loop, insert_point};
use judged::Case;
use judging::{cage, smoothed};
use num::Result;

/// A list of whole numbers out of the parameters.
fn numbers(case: &Case, name: &str) -> Vec<u32> {
    case.list(name).iter().map(|x| *x as u32).collect()
}

fn changed(case: &Case) -> Result<Cage> {
    let old = cage(case)?;
    let number = |name: &str| case.number(name) as u32;
    let edge = |name: &str| {
        let ends = numbers(case, name);
        [ends[0], ends[1]]
    };
    Ok(match case.word("how") {
        "point" => insert_point(&old, edge("at"), case.number("share"))?.cage,
        "loop" => insert_loop(&old, edge("start"), &case.list("shares"))?.cage,
        "cut" => cut_face(&old, number("face"), number("a"), number("b"))?.cage,
        "cuts" => {
            let places: Vec<([u32; 2], f64)> =
                case.rows("places").iter().map(|p| ([p[0] as u32, p[1] as u32], p[2])).collect();
            cut_faces(&old, &places, case.number("closed") > 0.0)?.cage
        }
        "divide" => {
            let parts = case.two("parts");
            divide_faces(&old, &numbers(case, "chosen"), [parts[0] as u32, parts[1] as u32])?.cage
        }
        "flat" => divide_all_flat(&old)?.cage,
        how => panic!("{}: nothing is called {how}", case.name),
    })
}

#[test]
fn forms_divide() {
    judged::compare("forms_divide", |case| smoothed(&changed(case)?));
}
