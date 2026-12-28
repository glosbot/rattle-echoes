// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Circles, ellipses and arcs through given points, against `cases/judged/curves.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{told, vec};
use geom::{Curve, Segment};
use std::f64::consts::TAU;

#[test]
fn curves() {
    judged::compare("curves", |case| {
        let point = |name| vec(case.three(name));
        let whole = |curve: Curve| Segment { curve, start: 0.0, end: TAU };
        let segment = match case.word("what") {
            "arc" => Segment::arc_through([point("a"), point("b"), point("c")])?,
            "circle" => whole(Curve::circle_through([point("a"), point("b"), point("c")])?),
            "from" => Segment::arc_from(point("a"), point("way"), point("c"))?,
            "ellipse" => whole(Curve::ellipse_through(point("centre"), point("tip"), point("point"))?),
            other => panic!("{other}"),
        };
        told(&segment, 5)
    });
}
