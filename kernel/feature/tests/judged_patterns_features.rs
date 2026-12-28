// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Patterns of features and faces against OpenCascade and OpenSCAD: `kernel/cases/judged/patterns_features.txt`.

#[path = "patterns/build.rs"]
mod build;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, cut, intersect, join, topology};
use build::{arc, at, line, plane, polygon, prism, rod, row};
use feature::{
    Along, Change, Distance, End, Operation, Row, Step, along, circle, cone, mirror, repeated, repeated_faces, rows,
    sphere, torus, varied, without,
};
use judged::{Case, compare};
use num::{Error, Fault, Matrix, Result, Vec3};
use std::f64::consts::TAU;

fn three(n: &[f64], from: usize) -> [f64; 3] {
    [n[from], n[from + 1], n[from + 2]]
}

/// One row of a body: `[what, kind, numbers...]`; see `ops/patterns_mirror.py`.
fn solid(shapes: &mut Shapes, row: &[f64]) -> Result<Body> {
    let n = &row[2..];
    match row[1] as u32 {
        0 => build::block(shapes, three(n, 0), three(n, 3)),
        1 => rod(shapes, at(three(n, 0)), at(three(n, 3)), n[6]),
        2 => {
            let end = |from: usize, radius: f64| End { centre: at(three(n, from)), radius };
            cone(shapes, end(0, n[6]), end(3, n[7]))
        }
        3 => {
            let corners: Vec<Vec3> = n[2..].chunks(2).map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
            prism(shapes, &[polygon(&corners)], n[0], n[1])
        }
        4 => sphere(shapes, at(three(n, 0)), n[3]),
        5 => torus(shapes, &build::axis(three(n, 0), three(n, 3))?, n[6], n[7]),
        other => Err(Error::argument(format!("there is no kind of solid {other}"))),
    }
}

fn built(shapes: &mut Shapes, rows: &[Vec<f64>]) -> Result<Body> {
    let mut body = solid(shapes, &rows[0])?;
    for row in &rows[1..] {
        let tool = solid(shapes, row)?;
        body = match row[0] as u32 {
            0 => join(shapes, &[&body, &tool])?,
            1 => cut(shapes, &body, &[&tool])?,
            _ => intersect(shapes, &body, &tool)?,
        };
    }
    Ok(body)
}

/// One row of a way: direction, count, spacing, symmetric.
fn way(n: &[f64]) -> Row {
    row(three(n, 0), n[3], n[4], n[5] != 0.0)
}

/// The places of a case, all from the functions under test.
fn places(case: &Case) -> Result<Vec<Matrix>> {
    let n = case.list("spread");
    let mut found = match case.word("how") {
        "row" => rows(&way(&n), None)?,
        "grid" => rows(&way(&n), Some(&way(&n[6..])))?,
        "circle" => {
            let axis = build::axis(three(&n, 0), three(&n, 3))?;
            circle(&axis, n[6] as u32, n[7].to_radians(), n[8] != 0.0)?
        }
        "mirror" => vec![Matrix::IDENTITY, mirror(&plane(three(&n, 0), three(&n, 3))?)?],
        "arc" => {
            let path = [arc(at(three(&n, 0)), n[3], n[4].to_radians(), n[5].to_radians())];
            let distance = Distance::Step(n[7]);
            let (count, turns) = (n[6] as u32, n[8] != 0.0);
            along(&Along { path: &path, count, distance, start: 0.0, symmetric: false, turns })?
        }
        "lines" => {
            let corners: Vec<Vec3> = n[3..].chunks(2).map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
            let path: Vec<_> = corners.windows(2).map(|two| line(two[0], two[1])).collect();
            let distance = Distance::Step(n[1]);
            let (count, turns) = (n[0] as u32, n[2] != 0.0);
            along(&Along { path: &path, count, distance, start: 0.0, symmetric: false, turns })?
        }
        other => return Err(Error::argument(format!("there is no way {other}"))),
    };
    let vary = case.list("vary");
    if !vary.is_empty() {
        let (centre, axis) = (at(three(&vary, 2)), at(three(&vary, 5)));
        let axis = axis.unit().ok_or_else(|| Error::argument("an axis without a direction"))?;
        found = varied(&found, &Change { centre, growth: vary[0], axis, angle: vary[1].to_radians() })?;
    }
    let skip: Vec<usize> = case.list("skip").iter().map(|x| *x as usize).collect();
    without(&found, &skip)
}

fn operation(number: f64) -> Operation {
    match number as u32 {
        0 => Operation::Join,
        1 => Operation::Cut,
        _ => Operation::Intersect,
    }
}

fn check(file: &str) {
    compare(file, |case| {
        let mut shapes = Shapes::default();
        let base = built(&mut shapes, &case.rows("base"))?;
        let rows = case.rows("tools");
        let tools = rows.iter().map(|row| solid(&mut shapes, row)).collect::<Result<Vec<_>>>()?;
        let steps: Vec<Step> =
            tools.iter().zip(&rows).map(|(tool, row)| Step { tool, operation: operation(row[0]) }).collect();
        let mut one = base.clone();
        for Step { tool, operation } in &steps {
            one = match operation {
                Operation::Join => join(&shapes, &[&one, tool])?,
                Operation::Cut => cut(&shapes, &one, &[tool])?,
                Operation::Intersect => intersect(&shapes, &one, tool)?,
            };
        }
        let places = places(case)?;
        let body = match case.word("by") {
            "faces" => {
                // The faces that the steps have made: those on no surface of the body before.
                let parts = topology(&shapes, &one)?;
                let new = |f: &u32| !base.mesh.surfaces.contains(&parts.faces[*f as usize].surface);
                let chosen: Vec<u32> = (0..parts.faces.len() as u32).filter(new).collect();
                repeated_faces(&mut shapes, &one, &parts, &chosen, &places)?
            }
            _ => repeated(&mut shapes, &one, &steps, &places)?,
        };
        ours::body(&shapes, &body)
    });
}

#[test]
fn patterns_features() {
    check("patterns_features");
}

/// As the judges see it, unchanged; it fails.
#[test]
#[ignore = "open: the judges have one edge where a body touches itself in a line, the kernel two or none"]
fn patterns_open_features() {
    check("patterns_open_features");
}

fn refused(result: Result<Body>, fault: Fault, word: &str) {
    let error = result.expect_err(word);
    assert!(error.fault == fault && error.text.contains(word), "{word}: {error}");
}

/// What OpenCascade does without complaint, or does not know at all.
#[test]
fn wrong_patterns() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = build::block(&mut shapes, [100.0, 20.0, 5.0], [0.0; 3])?;
    let hole = build::pin(&mut shapes, [10.0, 10.0, -1.0], 3.0, 7.0)?;
    let boss = build::pin(&mut shapes, [10.0, 10.0, 5.0], 3.0, 4.0)?;
    let cutting = [Step { tool: &hole, operation: Operation::Cut }];
    let joining = [Step { tool: &boss, operation: Operation::Join }];
    let spread = |count: u32, spacing: f64| rows(&row([1.0, 0.0, 0.0], count as f64, spacing, false), None);
    let beyond = spread(3, 60.0)?;
    refused(repeated(&mut shapes, &plate, &cutting, &beyond), Fault::Refused, "copy 2 of step 0 meets nothing");
    refused(repeated(&mut shapes, &plate, &joining, &beyond), Fault::Refused, "copy 2 of step 0 hangs in the air");
    // A boss that only touches what it would cut.
    let touching = [Step { tool: &boss, operation: Operation::Cut }];
    refused(repeated(&mut shapes, &plate, &touching, &spread(2, 20.0)?), Fault::Refused, "meets nothing");
    // The copy of an intersection that leaves nothing.
    let narrow = build::block(&mut shapes, [10.0, 30.0, 9.0], [0.0, -5.0, -2.0])?;
    let keeping = [Step { tool: &narrow, operation: Operation::Intersect }];
    let slab = intersect(&shapes, &plate, &narrow)?;
    refused(repeated(&mut shapes, &slab, &keeping, &spread(2, 40.0)?), Fault::Refused, "leaves nothing");

    let text = |result: Result<Vec<Matrix>>, fault: Fault, word: &str| {
        let error = result.expect_err(word);
        assert!(error.fault == fault && error.text.contains(word), "{word}: {error}");
    };
    text(spread(0, 10.0), Fault::Argument, "at least the original");
    text(spread(3, 0.0), Fault::Refused, "same place");
    text(spread(3, f64::NAN), Fault::Argument, "distance");
    let z = build::axis([0.0; 3], [0.0, 0.0, 1.0])?;
    text(circle(&z, 0, TAU, false), Fault::Argument, "at least the original");
    text(circle(&z, 3, 0.0, false), Fault::Refused, "same place");
    text(circle(&z, 3, 1.5 * TAU, false), Fault::Argument, "one turn");
    let three = spread(3, 10.0)?;
    text(without(&three, &[0]), Fault::Refused, "cannot be left out");
    text(without(&three, &[3]), Fault::Argument, "no copy 3");
    let shrink = Change { centre: Vec3::ZERO, growth: -0.5, axis: Vec3::Z, angle: 0.0 };
    text(varied(&three, &shrink), Fault::Refused, "times the size");

    refused(repeated(&mut shapes, &plate, &cutting, &three[1..]), Fault::Argument, "identity");
    refused(repeated(&mut shapes, &plate, &cutting, &[]), Fault::Argument, "at least the original");
    let sheet = Body { solid: false, ..plate.clone() };
    refused(repeated(&mut shapes, &sheet, &cutting, &three), Fault::Refused, "solid");
    let parts = topology(&shapes, &plate)?;
    refused(repeated_faces(&mut shapes, &plate, &parts, &[], &three), Fault::Argument, "faces");
    refused(repeated_faces(&mut shapes, &plate, &parts, &[99], &three), Fault::Argument, "faces");
    Ok(())
}
