// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curves that bend least, and whose bend changes least, against `cases/judged/curves-2_fair.txt`.

mod curves_2_told;
mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_2_told::{all_of, given, way};
use curves_told::points;
use geom::{Fair, fairest};
use num::Error;

#[test]
fn curves_2_fair() {
    judged::compare("curves-2_fair", |case| {
        let points = points(case, "points");
        let far = (points[1] - points[0]).length();
        let (kind, unit) =
            if case.word("kind") == "bend" { (Fair::LeastBend, far) } else { (Fair::LeastChange, far.powi(3)) };
        let length = Some(case.number("length")).filter(|&length| length > 0.0);
        let ends = given(case.rows("ways"), case.rows("bends"));
        let (curve, least) = fairest([points[0], points[1]], ends, kind, length)?;
        let curve = all_of(curve);
        let mut ours = curves_told::told(&curve, 5)?;
        ours.values.push(("way".into(), way(&curve, 200)?));
        ours.values.push(("energy".into(), vec![least * unit]));
        Ok::<_, Error>(ours)
    });
}
