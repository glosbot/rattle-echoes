// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Patterns in rows against the two judges, and the wrong input that OpenCascade does not know.

#[path = "patterns/build.rs"]
mod build;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes};
use feature::{Row, grid, joined, rows, without};
use judged::Case;
use num::{Fault, Matrix, Result, Vec3};

/// The body that is copied: a pin, or a prism of the outline with an optional round hole.
fn one(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let [x, y, z] = case.three("at");
    let [cx, cy, r] = case.three("hole");
    let height = case.number("height");
    if case.word("shape") == "pin" {
        return build::pin(shapes, [x + cx, y + cy, z], r, height);
    }
    let corners: Vec<Vec3> = case.rows("outline").iter().map(|p| Vec3::new(p[0] + x, p[1] + y, 0.0)).collect();
    let mut borders = vec![build::polygon(&corners)];
    if r > 0.0 {
        borders.push(build::border(vec![build::arc(Vec3::new(x + cx, y + cy, 0.0), r, std::f64::consts::TAU, 0.0)]));
    }
    build::prism(shapes, &borders, z, z + height)
}

/// The list of places of the case, made by the functions under test.
fn places(case: &Case) -> Result<Vec<Matrix>> {
    let over = case.number("over") != 0.0;
    let mut all = Vec::new();
    for row in case.rows("rows") {
        let (direction, count, value) = (build::at([row[0], row[1], row[2]]), row[3] as u32, row[4]);
        let symmetric = row[5] != 0.0;
        all.push(match over {
            true => Row::over(direction, count, value, symmetric)?,
            false => Row { direction, count, spacing: value, symmetric },
        });
    }
    let places = match all.len() {
        1 => rows(&all[0], None)?,
        2 => rows(&all[0], Some(&all[1]))?,
        _ => grid(&all)?,
    };
    let skip: Vec<usize> = case.list("skip").iter().map(|n| *n as usize).collect();
    match skip.is_empty() {
        true => Ok(places),
        false => without(&places, &skip),
    }
}

#[test]
fn patterns_row() {
    judged::compare("patterns_row", |case| {
        let mut shapes = Shapes::default();
        let places = places(case)?;
        let body = one(&mut shapes, case)?;
        let base = case.list("base");
        let result = match base[0] > 0.0 {
            true => {
                let plate = build::block(&mut shapes, [base[0], base[1], base[2]], [base[3], base[4], base[5]])?;
                build::on(&mut shapes, &plate, &body, &places)?
            }
            false => joined(&mut shapes, &[&body], &places)?,
        };
        ours::body(&shapes, &result)
    });
}

fn refused<T: std::fmt::Debug>(result: Result<T>, fault: Fault, word: &str) {
    let error = result.unwrap_err();
    assert_eq!(error.fault, fault, "{error}");
    assert!(error.text.contains(word), "{error}");
}

fn row(count: u32, spacing: f64) -> Row {
    Row { direction: Vec3::X, count, spacing, symmetric: false }
}

#[test]
fn wrong_rows() {
    refused(rows(&row(0, 5.0), None), Fault::Argument, "at least the original");
    refused(rows(&row(3, 0.0), None), Fault::Refused, "same place");
    refused(rows(&row(3, f64::NAN), None), Fault::Argument, "direction and a distance");
    refused(rows(&row(3, f64::INFINITY), None), Fault::Argument, "direction and a distance");
    refused(grid(&[row(2, 5.0), row(0, 5.0)]), Fault::Argument, "at least the original");
    refused(Row::over(Vec3::X, 1, 20.0, false), Fault::Argument, "at least two");
    refused(Row::over(Vec3::X, 0, 20.0, true), Fault::Argument, "at least two");
    // A total length of 0 puts all copies in one place.
    refused(rows(&Row::over(Vec3::X, 3, 0.0, false).unwrap(), None), Fault::Refused, "same place");
}

#[test]
fn wrong_left_out() {
    let places = rows(&row(4, 10.0), None).unwrap();
    refused(without(&places, &[4]), Fault::Argument, "no copy 4");
    refused(without(&places, &[1, 9]), Fault::Argument, "no copy 9");
    refused(without(&places, &[0]), Fault::Refused, "original");
    // A list whose first place is not that of the original cannot be joined.
    let mut shapes = Shapes::default();
    let body = build::block(&mut shapes, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0]).unwrap();
    refused(joined(&mut shapes, &[&body], &places[1..]), Fault::Argument, "original");
    refused(joined(&mut shapes, &[&body], &[]), Fault::Argument, "at least the original");
}
