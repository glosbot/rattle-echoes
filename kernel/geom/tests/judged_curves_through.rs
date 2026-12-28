// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Open splines through points, with and without directions, against `cases/judged/curves_through.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{points, told, vec};
use geom::{Curve, Segment, Spline};
use num::Vec3;

fn built(case: &judged::Case) -> num::Result<Spline> {
    let through = points(case, "points");
    // A row [1, x, y, z] is a direction, [0, 0, 0, 0] none
    let ways: Vec<Option<Vec3>> =
        case.rows("dirs").iter().map(|row| (row[0] == 1.0).then(|| vec([row[1], row[2], row[3]]))).collect();
    match case.word("what") {
        "with" => Spline::through_with(&through, case.number("closed") == 1.0, &ways),
        "at" => Spline::through_at(&through, &case.list("places"), &ways),
        other => panic!("{other}"),
    }
}

#[test]
fn curves_through() {
    judged::compare("curves_through", |case| {
        let spline = built(case)?;
        let (start, end) = spline.domain();
        told(&Segment { curve: Curve::Spline(spline.into()), start, end }, 5)
    });
}
