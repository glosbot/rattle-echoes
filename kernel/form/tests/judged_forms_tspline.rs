// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages with T-junctions against the sum of T-splines in OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_tspline.py`.

// The reader finds the cases by CARGO_MANIFEST_DIR. `kernel/build.py` gives that only to tests that name it.
#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cut, TCage, TFace, edge};
use judged::Case;
use judging::smoothed;
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// The ring out of its rectangles and points.
fn ring(case: &Case) -> Result<TCage> {
    let [n, m] = case.two("size").map(|x| x as i64);
    let unit = case.number("unit");
    let rows = case.rows("points");
    let number: BTreeMap<[i64; 2], u32> =
        rows.iter().enumerate().map(|(i, p)| ([p[0] as i64, p[1] as i64], i as u32)).collect();
    let find = |u: i64, v: i64| number.get(&[u.rem_euclid(n), v.rem_euclid(m)]).copied();
    let mut cage = TCage { points: rows.iter().map(|p| Vec3::new(p[2], p[3], p[4])).collect(), ..TCage::default() };
    for face in case.rows("faces") {
        let [a, b, c, d] = [face[0] as i64, face[1] as i64, face[2] as i64, face[3] as i64];
        let ways: [Vec<[i64; 2]>; 4] = [
            (a..c).map(|u| [u, b]).collect(),
            (b..d).map(|v| [c, v]).collect(),
            (a + 1..=c).rev().map(|u| [u, d]).collect(),
            (b + 1..=d).rev().map(|v| [a, v]).collect(),
        ];
        let sides =
            ways.map(|way| way.iter().filter_map(|[u, v]| find(*u, *v).map(|i| (i, [*u, *v]))).collect::<Vec<_>>());
        let all: Vec<(u32, [i64; 2])> = sides.iter().flatten().copied().collect();
        for (k, (i, from)) in all.iter().enumerate() {
            let (j, to) = all[(k + 1) % all.len()];
            let long = ((from[0] - to[0]).abs() + (from[1] - to[1]).abs()) as f64 / unit;
            if long != 1.0 && cage.steps.insert(edge(*i, j), long).is_some_and(|old| old != long) {
                return Err(Error::refused("two lengths for one edge"));
            }
        }
        cage.faces.push(TFace { sides: sides.map(|side| side.iter().map(|(i, _)| *i).collect()) });
    }
    cage.check()?;
    Ok(cage)
}

#[test]
fn forms_tspline() {
    judged::compare("forms_tspline", |case| {
        let mut cage = ring(case)?;
        if case.word("how") == "divide" {
            let faces: Vec<u32> = case.list("chosen").iter().map(|f| *f as u32).collect();
            let cut = match case.word("way") {
                "first" => Cut::First,
                "second" => Cut::Second,
                _ => Cut::Both,
            };
            cage = cage.divided(&faces, cut)?;
        }
        smoothed(&cage.to_cage()?)
    });
}
