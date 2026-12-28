// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sweeps whose path comes back to the body, against OpenCascade, OpenSCAD and formulas: the cases
//! `kernel/cases/judged/sweep_crossing.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[path = "sweeps/shapes.rs"]
mod shapes;

use body::Shapes;
use feature::{Stand, Sweep, Ways, sweep_by};
use judged::{Case, Ours, compare};
use num::Result;
use shapes::{path, place, ring, vector};

fn swept(case: &Case) -> Result<Ours> {
    let borders: Vec<_> = case.rows("rings").iter().enumerate().map(|(k, r)| ring(r, k > 0)).collect();
    let way = path(&case.rows("path"));
    let step = Sweep {
        place: place(&case.list("place")),
        borders: &borders,
        path: &way,
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    let stand = match case.word("stand") {
        "upright" => Stand::Upright(vector(&case.list("toward"))),
        _ => Stand::Across,
    };
    let mut shapes = Shapes::default();
    let body = sweep_by(&mut shapes, &step, &Ways { stand, ..Ways::default() })?;
    ours::body(&shapes, &body)
}

#[test]
fn crossing() {
    compare("sweep_crossing", swept);
}
