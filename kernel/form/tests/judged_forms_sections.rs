// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages from outlines against OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_sections.py`.
// The reader finds the cases by CARGO_MANIFEST_DIR. `kernel/build.py` gives that only to tests that name it.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cage, Station, extruded, lofted, swept, turned};
use geom::Frame;
use judged::Case;
use judging::smoothed;
use num::{Result, Vec2, Vec3};

fn vector(p: &[f64]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

fn points(case: &Case, name: &str) -> Vec<Vec3> {
    case.rows(name).iter().map(|p| vector(p)).collect()
}

fn yes(case: &Case, name: &str) -> bool {
    case.number(name) != 0.0
}

fn cage(case: &Case) -> Result<Cage> {
    match case.word("how") {
        "extruded" => {
            let way = vector(&case.list("way"));
            let divide = case.number("divide") as u32;
            extruded(&points(case, "outline"), yes(case, "closed"), way, divide, yes(case, "lids"))
        }
        "turned" => {
            let axis = Frame::around(vector(&case.list("origin")), vector(&case.list("axis"))).expect("an axis");
            let angle = case.number("degrees").to_radians();
            let around = case.number("around") as u32;
            turned(&points(case, "outline"), yes(case, "closed"), &axis, angle, around, yes(case, "lids"))
        }
        "lofted" => {
            let sections: Vec<Vec<Vec3>> =
                points(case, "points").chunks(case.number("n") as usize).map(<[Vec3]>::to_vec).collect();
            lofted(&sections, yes(case, "closed"), yes(case, "loops"), yes(case, "lids"))
        }
        "swept" => {
            let outline: Vec<Vec2> = case.rows("outline").iter().map(|p| Vec2::new(p[0], p[1])).collect();
            // A case without stations has one row without numbers
            let stations: Vec<Station> = case
                .rows("stations")
                .iter()
                .filter(|s| !s.is_empty())
                .map(|s| Station { scale: s[0], twist: s[1].to_radians() })
                .collect();
            let stations = (!stations.is_empty()).then_some(stations.as_slice());
            let (closed, loops) = (yes(case, "closed"), yes(case, "loops"));
            swept(&outline, closed, &points(case, "path"), loops, stations, yes(case, "lids"))
        }
        other => panic!("there is no operation {other}"),
    }
}

#[test]
fn forms_sections() {
    judged::compare("forms_sections", |case| smoothed(&cage(case)?));
}
