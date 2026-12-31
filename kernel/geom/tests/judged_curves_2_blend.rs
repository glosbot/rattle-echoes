// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves that join two others smoothly, against `cases/judged/curves-2_blend.txt`.

mod curves_2_told;
mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_2_told::{all_of, piece, way};
use geom::{Segment, Smooth, blend};
use num::{Error, Result};

#[test]
fn curves_2_blend() {
    judged::compare("curves-2_blend", |case| {
        let pieces = case.rows("pieces").iter().map(|row| piece(row)).collect::<Result<Vec<Segment>>>()?;
        let at_end = case.two("at_end").map(|end| end == 1.0);
        let smooth = case.two("bend").map(|bend| if bend == 1.0 { Smooth::Bend } else { Smooth::Direction });
        let curve = all_of(blend((&pieces[0], at_end[0]), (&pieces[1], at_end[1]), smooth, case.two("pull"))?);
        let mut ours = curves_told::told(&curve, 5)?;
        ours.values.push(("way".into(), way(&curve, 200)?));
        Ok::<_, Error>(ours)
    });
}
