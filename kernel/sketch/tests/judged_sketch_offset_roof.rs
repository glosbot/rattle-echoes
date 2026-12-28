// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Straight roofs against OpenCascade and OpenSCAD: the cases `kernel/cases/judged/sketch-offset-roof.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use feature::sew;
use num::{Fault, Vec3};
use sketch::{Area, Curve, CurveKind, Drawing, areas, roof};
use std::collections::BTreeMap;

fn add(drawing: &mut Drawing, kind: CurveKind) {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
}

/// The area inside the first border of `rows`, [border, x, y], and outside of the others.
fn given(case: &judged::Case) -> Area {
    let mut borders: BTreeMap<u32, Vec<Vec3>> = BTreeMap::new();
    for row in case.rows("rows") {
        borders.entry(row[0] as u32).or_default().push(Vec3::new(row[1], row[2], 0.0));
    }
    let mut drawing = Drawing::default();
    for places in borders.values() {
        let points: Vec<u32> = places.iter().map(|&place| drawing.point(place)).collect();
        for i in 0..points.len() {
            add(&mut drawing, CurveKind::Line { start: points[i], end: points[(i + 1) % points.len()] });
        }
    }
    let found = areas(&drawing).expect("areas").into_iter().find(|area| area.borders.len() == borders.len());
    found.unwrap_or_else(|| panic!("{}: there is no area with {} borders", case.name, borders.len()))
}

#[test]
fn straight_roofs() {
    judged::compare("sketch-offset-roof", |case| {
        let faces = roof(&given(case))?.solid(case.number("slope").to_radians())?;
        let mut shapes = Shapes::default();
        let body = sew(&mut shapes, &faces)?;
        assert!(body.solid, "{}: the roof is not closed", case.name);
        ours::body(&shapes, &body)
    });
}

/// No case of the file: an error that says "not written yet" does not count as refused there.
#[test]
fn a_circle_is_missing() {
    let mut drawing = Drawing::default();
    let centre = drawing.point(Vec3::new(0.0, 0.0, 0.0));
    add(&mut drawing, CurveKind::Circle { centre, radius: 5.0 });
    let error = roof(&areas(&drawing).expect("a circle")[0]).expect_err("no straight sides");
    assert_eq!(error.fault, Fault::Missing, "{}", error.text);
}
