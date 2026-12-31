// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Contour flanges against OpenCascade, OpenSCAD and the volume by hand (`cases/judged/sheet-metal-contour.txt`), and
//! what a contour flange has to refuse.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use geom::{Curve, Frame, Segment};
use num::{Result, Vec3};
use sheet::*;

fn straight(from: [f64; 2], to: [f64; 2]) -> Segment {
    let (a, b) = (Vec3::new(from[0], from[1], 0.0), Vec3::new(to[0], to[1], 0.0));
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

/// Angles in degrees.
fn arc(centre: [f64; 2], radius: f64, from: f64, to: f64) -> Segment {
    let frame = Frame { origin: Vec3::new(centre[0], centre[1], 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start: from.to_radians(), end: to.to_radians() }
}

fn made(rule: &Rule, line: &[Segment], left: bool, reach: [f64; 2], radius: Option<f64>) -> Result<Sheet> {
    Sheet::contour(rule, &Frame::WORLD, &Contour { line, left, reach, radius })
}

#[test]
fn contour_cases() {
    judged::compare("sheet-metal-contour", |case| {
        let rule = Rule { radius: case.number("r"), ..Rule::new(case.number("t")) };
        let pieces = case.rows("line");
        let line: Vec<_> =
            pieces
                .iter()
                .map(|p| {
                    if p[0] == 1.0 { arc([p[1], p[2]], p[3], p[4], p[5]) } else { straight([p[1], p[2]], [p[3], p[4]]) }
                })
                .collect();
        let radius = (case.number("radius") != case.number("r")).then(|| case.number("radius"));
        let sheet = made(&rule, &line, case.word("left") == "1", case.two("reach"), radius)?;
        let mut shapes = Shapes::default();
        let body = sheet.body(&mut shapes)?;
        ours::body(&shapes, &body)
    });
}

fn refused(result: Result<Sheet>, what: &str) {
    match result {
        Ok(_) => panic!("{what} was made"),
        Err(error) => assert!(
            matches!(error.fault, num::Fault::Refused | num::Fault::Argument),
            "{what}: not refused but {error}"
        ),
    }
}

#[test]
fn contours_that_cannot_be_made() {
    let rule = Rule { radius: 3.0, ..Rule::new(2.0) };
    let make = |line: &[Segment]| made(&rule, line, true, [0.0, 10.0], None);
    let square = [
        straight([0.0, 0.0], [30.0, 0.0]),
        straight([30.0, 0.0], [30.0, 30.0]),
        straight([30.0, 30.0], [0.0, 30.0]),
        straight([0.0, 30.0], [0.0, 0.0]),
    ];
    refused(make(&square), "a closed line");
    let gap = [straight([0.0, 0.0], [30.0, 0.0]), straight([31.0, 0.0], [31.0, 30.0])];
    refused(make(&gap), "a line with a gap");
    // The sheet lies on the inner side of this arc, whose radius is less than the thickness
    let tight = [straight([0.0, 0.0], [30.0, 0.0]), arc([30.0, 1.0], 1.0, -90.0, 0.0)];
    refused(make(&tight), "an arc too tight for the sheet");
    let short =
        [straight([0.0, 0.0], [30.0, 0.0]), straight([30.0, 0.0], [30.0, 4.0]), straight([30.0, 4.0], [60.0, 4.0])];
    refused(make(&short), "a piece shorter than its two bends");
    refused(make(&[]), "no line");
    refused(made(&rule, &square[..2], true, [10.0, 10.0], None), "no width");
}
