// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whole cages from halves and sectors, against OpenCascade and OpenSCAD. The parameters stand in
//! `cases/judges/ops/forms_symmetry.py`.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cage, Symmetry, mirrored_half, symmetric, turned_copies};
use geom::Frame;
use judged::Case;
use judging::{cage, smoothed};
use num::{Result, Vec3};

fn three(case: &Case, name: &str) -> Vec3 {
    let [x, y, z] = case.three(name);
    Vec3::new(x, y, z)
}

fn follow(case: &Case, before: &Cage, frame: &Frame) -> Result<Cage> {
    let count = case.number("count") as u32;
    let tolerance = case.number("tolerance");
    let found = if count == 0 {
        Symmetry::find(before, frame, tolerance)?
    } else {
        Symmetry::find_turned(before, frame, count, tolerance)?
    };
    let chosen: Vec<u32> = case.list("chosen").iter().map(|i| *i as u32).collect();
    let (origin, shift, scale) = (frame.origin, three(case, "shift"), case.number("scale"));
    found.follow(before, &chosen, |p| origin + (p + shift - origin) * scale)
}

#[test]
fn forms_symmetry() {
    judged::compare("forms_symmetry", |case| {
        let before = cage(case)?;
        let frame = Frame::around(three(case, "origin"), three(case, "normal")).expect("a frame");
        let after = match case.word("how") {
            "mirrored" => mirrored_half(&before, &frame)?,
            "turned" => turned_copies(&before, &frame, case.number("count") as u32)?,
            "symmetric" => symmetric(&before, &frame, case.number("tolerance"))?,
            "follow" => follow(case, &before, &frame)?,
            other => panic!("{other}"),
        };
        smoothed(&after)
    });
}
