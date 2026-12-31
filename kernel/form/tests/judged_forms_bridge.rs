// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Filled holes and bridges against OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_bridge.py`.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cage, End, Fill, bridge, fill_hole};
use judged::Case;
use judging::{cage, smoothed, whole};
use num::Result;

/// An end of a bridge: `rim` with the number of a rim, or `faces` with the numbers of faces.
fn end<'a>(case: &Case, name: &str, numbers: &'a [u32]) -> End<'a> {
    if case.word(name) == "rim" { End::Rim(numbers[0] as usize) } else { End::Faces(numbers) }
}

fn edited(case: &Case) -> Result<Cage> {
    let given = cage(case)?;
    if case.word("how") == "fill_hole" {
        let fill = match case.word("fill") {
            "face" => Fill::Face,
            "fan" => Fill::Fan,
            "strips" => Fill::Strips,
            other => panic!("no fill {other}"),
        };
        return Ok(fill_hole(&given, case.number("rim") as usize, fill)?.cage);
    }
    let (a, b) = (whole(&case.list("a_at")), whole(&case.list("b_at")));
    let (rows, twist) = (case.number("rows") as u32, case.number("twist") as i32);
    Ok(bridge(&given, end(case, "a", &a), end(case, "b", &b), rows, twist)?.cage)
}

#[test]
fn forms_bridge() {
    judged::compare("forms_bridge", |case| smoothed(&edited(case)?));
}
