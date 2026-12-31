// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Extrusions of faces and of rim edges against OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_extend.py`.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cage, Creased, Way, extrude_each, extrude_edges, extrude_faces};
use judged::Case;
use judging::{cage, chosen, pairs, smoothed, vector};
use num::Result;

fn made(case: &Case, start: &Cage) -> Result<Cage> {
    let creased = Creased { foot: case.number("foot") != 0.0, rim: case.number("rim") != 0.0 };
    let numbers = case.list("way");
    let way = match case.word("kind") {
        "along" => Way::Along(vector(&numbers)),
        "normal" => Way::Normal(numbers[0]),
        other => panic!("{other} is no way"),
    };
    let steps = case.number("steps") as u32;
    let faces = || chosen(case, "chosen");
    Ok(match case.word("how") {
        "faces" => extrude_faces(start, &faces(), way, steps, creased)?.cage,
        "each" => extrude_each(start, &faces(), way, steps, creased)?.cage,
        "edges" => extrude_edges(start, &pairs(case, "chosen"), vector(&numbers), steps, creased)?.cage,
        other => panic!("{other} is no extrusion"),
    })
}

#[test]
fn forms_extend() {
    judged::compare("forms_extend", |case| smoothed(&made(case, &cage(case)?)?));
}
