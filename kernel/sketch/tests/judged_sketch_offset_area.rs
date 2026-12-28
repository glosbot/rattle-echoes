// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Offsets of areas against OpenCascade and OpenSCAD: the cases `kernel/cases/judged/sketch-offset-area.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
mod offset_rows;
#[path = "../../cases/ours.rs"]
mod ours;

use num::{Fault, Vec3};
use offset_rows::{add, corners, drawn, ellipse, raised, within};
use sketch::{Area, Corners, CurveKind, Drawing, areas, offset_areas};
use std::collections::BTreeMap;

/// Draws the borders of each area of `rows`, [area, border, kind, x, y, ...], in a drawing of its own, because areas of
/// the case may touch and overlap. Holes that are whole ellipses are in `ellipses`, [area, x, y, a, b].
fn given(case: &judged::Case) -> num::Result<Vec<Area>> {
    let mut all: BTreeMap<u32, BTreeMap<u32, Vec<Vec<f64>>>> = BTreeMap::new();
    for row in case.rows("rows") {
        all.entry(row[0] as u32).or_default().entry(row[1] as u32).or_default().push(row[2..].to_vec());
    }
    let ellipses = if case.name.starts_with("ellipse") { case.rows("ellipses") } else { Vec::new() };
    let mut found = Vec::new();
    for (number, borders) in all {
        let mut drawing = Drawing::default();
        let mut curves = Vec::new();
        for rows in borders.values() {
            curves.extend(drawn(&mut drawing, rows, true));
        }
        for row in ellipses.iter().filter(|row| row[0] as u32 == number) {
            curves.extend(ellipse(&mut drawing, [row[1], row[2], row[3], row[4]]));
        }
        found.extend(within(&drawing, &curves)?);
    }
    Ok(found)
}

#[test]
fn areas_offset() {
    judged::compare("sketch-offset-area", |case| {
        raised(&offset_areas(&given(case)?, case.number("d"), corners(case))?)
    });
}

/// What no judge can say: the program of the other side takes a distance of 0.
#[test]
fn refused() {
    let square = |drawing: &mut Drawing, z: f64| {
        let corners = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let points = corners.map(|(x, y)| drawing.point(Vec3::new(x, y, z)));
        for i in 0..4 {
            add(drawing, CurveKind::Line { start: points[i], end: points[(i + 1) % 4] });
        }
    };
    let mut flat = Drawing::default();
    square(&mut flat, 0.0);
    let one = areas(&flat).expect("a square");
    for wrong in [0.0, -0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let error = offset_areas(&one, wrong, Corners::Sharp).expect_err("refused");
        assert_eq!(error.fault, Fault::Refused, "{wrong}: {}", error.text);
    }
    square(&mut flat, 5.0);
    let two = areas(&flat).expect("two squares");
    assert_eq!(two.len(), 2);
    let error = offset_areas(&two, 1.0, Corners::Sharp).expect_err("two planes");
    assert_eq!(error.fault, Fault::Refused, "{}", error.text);
    assert!(offset_areas(&[], 1.0, Corners::Sharp).expect("no area").is_empty());
}
