// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Patterns around an axis against the two judges, and the wrong input that OpenCascade does not know.

#[path = "patterns/build.rs"]
mod build;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, join};
use feature::{Axis, circle, circle_level, joined, screw};
use judged::Case;
use num::{Fault, Matrix, Result, Vec3};
use std::f64::consts::{PI, TAU};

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

/// The list of places of the case, made by the functions under test. An axis of length 0 goes to them as it is.
fn places(case: &Case) -> Result<Vec<Matrix>> {
    let direction = build::at(case.three("axis"));
    let origin = build::at(case.three("origin"));
    let axis = Axis { origin, direction: direction.unit().unwrap_or(Vec3::ZERO) };
    let (count, symmetric) = (case.number("count") as u32, case.number("symmetric") != 0.0);
    let angle = case.number("angle").to_radians();
    match case.word("how") {
        "circle" => circle(&axis, count, angle, symmetric),
        "level" => circle_level(&axis, build::at(case.three("centre")), count, angle, symmetric),
        _ => screw(&axis, count, angle, case.number("rise"), symmetric),
    }
}

#[test]
fn patterns_circle() {
    judged::compare("patterns_circle", |case| {
        let mut shapes = Shapes::default();
        let places = places(case)?;
        let body = one(&mut shapes, case)?;
        let mut all = joined(&mut shapes, &[&body], &places)?;
        let base = case.list("base");
        if base[0] > 0.0 {
            let plate = build::block(&mut shapes, [base[0], base[1], base[2]], [base[3], base[4], base[5]])?;
            all = join(&mut shapes, &[&plate, &all])?;
        }
        let disc = case.list("disc");
        if disc[0] > 0.0 {
            let round = build::pin(&mut shapes, [disc[2], disc[3], disc[4]], disc[0], disc[1])?;
            all = join(&mut shapes, &[&round, &all])?;
        }
        ours::body(&shapes, &all)
    });
}

const Z: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };

fn refused<T: std::fmt::Debug>(result: Result<T>, fault: Fault, word: &str) {
    let error = result.unwrap_err();
    assert_eq!(error.fault, fault, "{error}");
    assert!(error.text.contains(word), "{error}");
}

#[test]
fn wrong_circle() {
    refused(circle(&Z, 0, TAU, false), Fault::Argument, "at least the original");
    refused(circle(&Z, 4, 0.0, false), Fault::Refused, "same place");
    refused(circle(&Z, 4, 1.5 * TAU, false), Fault::Argument, "up to one turn");
    refused(circle(&Z, 4, -TAU - 0.01, false), Fault::Argument, "up to one turn");
    refused(circle(&Z, 4, f64::NAN, false), Fault::Argument, "up to one turn");
    refused(circle(&Axis { direction: Vec3::Z * 2.0, ..Z }, 4, PI, false), Fault::Argument, "length 1");
}

#[test]
fn wrong_level_and_screw() {
    let beside = Vec3::new(5.0, 0.0, 0.0);
    refused(circle_level(&Z, Vec3::Z * 3.0, 4, TAU, false), Fault::Refused, "beside the axis");
    refused(circle_level(&Z, Vec3::new(f64::NAN, 0.0, 0.0), 4, TAU, false), Fault::Refused, "beside the axis");
    refused(circle_level(&Z, beside, 0, TAU, false), Fault::Argument, "at least the original");
    refused(screw(&Z, 4, 1.0, 0.0, false), Fault::Refused, "rise");
    refused(screw(&Z, 4, f64::NAN, 1.0, false), Fault::Argument, "numbers");
    refused(screw(&Z, 4, 1.0, f64::INFINITY, false), Fault::Argument, "numbers");
    refused(screw(&Z, 0, 1.0, 1.0, false), Fault::Argument, "at least the original");
}
