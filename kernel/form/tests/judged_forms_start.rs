// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The cages to begin with against OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_start.py`.
// The reader finds the cases by CARGO_MANIFEST_DIR. `kernel/build.py` gives that only to tests that name it.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cage, Ends, Meets, ball, cuboid, cylinder, quad_ball, ring, sheet};
use geom::Frame;
use judged::Case;
use judging::smoothed;
use num::{Result, Vec3};

fn point(case: &Case, name: &str) -> Vec3 {
    let [x, y, z] = case.three(name);
    Vec3::new(x, y, z)
}

fn frame(case: &Case) -> Frame {
    let (x, y) = (point(case, "x"), point(case, "y"));
    Frame { origin: point(case, "origin"), x, y, z: x.cross(y) }
}

fn whole(case: &Case, name: &str) -> u32 {
    case.number(name) as u32
}

fn meets(case: &Case) -> Meets {
    if case.word("meets") == "surface" { Meets::Surface } else { Meets::Cage }
}

fn cage(case: &Case) -> Result<Cage> {
    let n = |name| whole(case, name);
    match case.word("how") {
        "cuboid" => {
            let divide = case.three("divide").map(|d| d as u32);
            cuboid(point(case, "low"), point(case, "high"), divide)
        }
        "sheet" => sheet(&frame(case), case.two("size"), case.two("divide").map(|d| d as u32)),
        "cylinder" => {
            let ends = match case.word("ends") {
                "open" => Ends::Open,
                word => Ends::Fan { sharp: word == "sharp" },
            };
            let (radius, height) = (case.number("radius"), case.number("height"));
            cylinder(&frame(case), radius, height, n("around"), n("along"), ends, meets(case))
        }
        "ball" => ball(&frame(case), case.number("radius"), n("around"), n("along"), meets(case)),
        "quad_ball" => quad_ball(point(case, "centre"), case.number("radius"), n("divide"), meets(case)),
        "ring" => ring(&frame(case), case.number("major"), case.number("minor"), n("around"), n("tube"), meets(case)),
        other => panic!("there is no cage {other}"),
    }
}

#[test]
fn forms_start() {
    judged::compare("forms_start", |case| smoothed(&cage(case)?));
}
