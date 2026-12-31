// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Welding, cutting open, erasing and deleting against OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_weld.py`.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{
    Cage, WeldAt, delete_faces, erase_edges, erase_points, merge_edges, merge_rims, unweld_edges, weld_near,
    weld_points,
};
use judged::Case;
use judging::{cage, pairs, smoothed, whole};
use num::{Result, Vec3};
use std::collections::BTreeSet;

fn at(case: &Case) -> WeldAt {
    if case.word("at") == "first" { WeldAt::First } else { WeldAt::Middle }
}

fn edited(case: &Case) -> Result<Cage> {
    let given = cage(case)?;
    Ok(match case.word("how") {
        "weld_points" => {
            let groups: Vec<Vec<u32>> = case.rows("groups").iter().map(|g| whole(g)).collect();
            weld_points(&given, &groups, at(case))?.cage
        }
        "weld_near" => weld_near(&given, case.number("distance"))?.cage,
        "unweld_edges" => {
            // The two sides of a cut lie on each other: the points of the faces `moved` go away by `lift`
            let mut cut = unweld_edges(&given, &pairs(case, "pick"))?;
            let [x, y, z] = case.three("lift");
            let points: BTreeSet<u32> =
                whole(&case.list("moved")).iter().flat_map(|&f| cut.faces[f as usize].clone()).collect();
            points.iter().for_each(|&i| cut.points[i as usize] = cut.points[i as usize] + Vec3::new(x, y, z));
            cut
        }
        "merge_rims" => {
            let [a, b] = case.two("rims");
            merge_rims(&given, a as usize, b as usize, at(case))?.cage
        }
        "merge_edges" => {
            let pick = pairs(case, "pick");
            merge_edges(&given, pick[0], pick[1], at(case))?.cage
        }
        "erase_edges" => erase_edges(&given, &pairs(case, "pick"), case.number("dissolve") != 0.0)?.cage,
        "erase_points" => erase_points(&given, &whole(&case.list("which")))?.cage,
        "delete_faces" => delete_faces(&given, &whole(&case.list("which")))?.cage,
        other => panic!("no operation {other}"),
    })
}

#[test]
fn forms_weld() {
    judged::compare("forms_weld", |case| smoothed(&edited(case)?));
}
