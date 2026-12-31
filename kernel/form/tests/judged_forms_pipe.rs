// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The skin around a network of links against OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_pipe.py`.
// The reader finds the cases by CARGO_MANIFEST_DIR. `kernel/build.py` gives that only to tests that name it.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cage, Node, PipeOptions, pipe};
use judged::Case;
use judging::smoothed;
use num::{Result, Vec3};

fn cage(case: &Case) -> Result<Cage> {
    let nodes: Vec<Node> =
        case.rows("nodes").iter().map(|n| Node { place: Vec3::new(n[0], n[1], n[2]), radius: n[3] }).collect();
    // A network without links has one row without numbers
    let links: Vec<[u32; 2]> =
        case.rows("links").iter().filter(|l| !l.is_empty()).map(|l| [l[0] as u32, l[1] as u32]).collect();
    pipe(&nodes, &links, &PipeOptions { along: case.number("along") as u32 })
}

#[test]
fn forms_pipe() {
    judged::compare("forms_pipe", |case| smoothed(&cage(case)?));
}
