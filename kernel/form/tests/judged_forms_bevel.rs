// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces inside faces, sliding loops and bevelled edges against OpenCascade and OpenSCAD. What the parameters mean stands
//! in `cases/judges/ops/forms_bevel.py`.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cage, Chain, Inset, bevel_edges, inset, slide_edges};
use judged::Case;
use judging::{cage, smoothed};
use num::Result;

fn changed(case: &Case) -> Result<Cage> {
    let old = cage(case)?;
    let chain = || {
        let points = case.list("chain").iter().map(|x| *x as u32).collect();
        Chain { points, closed: case.number("closed") > 0.0 }
    };
    Ok(match case.word("how") {
        "inset" => {
            let chosen: Vec<u32> = case.list("chosen").iter().map(|x| *x as u32).collect();
            let by = case.number("by");
            let by = if case.word("way") == "share" { Inset::Share(by) } else { Inset::Distance(by) };
            inset(&old, &chosen, by)?.cage
        }
        "slide" => slide_edges(&old, &chain(), case.number("share"))?,
        "bevel" => bevel_edges(&old, &chain(), case.number("width"))?.cage,
        how => panic!("{}: nothing is called {how}", case.name),
    })
}

#[test]
fn forms_bevel() {
    judged::compare("forms_bevel", |case| smoothed(&changed(case)?));
}
