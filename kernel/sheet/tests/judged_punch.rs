// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Punched holes against OpenCascade, OpenSCAD and formulas (`cases/judged/sheet-metal-punch.txt`), and what a punch has
//! to refuse.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use area2d::Border;
use body::Shapes;
use geom::{Curve, Frame, Segment};
use num::{Vec2, Vec3};
use sheet::*;

fn plate(t: f64) -> Sheet {
    let corners = [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)].map(|(x, y)| Vec3::new(x, y, 0.0));
    let border: Border = (0..4)
        .map(|i| {
            let way = corners[(i + 1) % 4] - corners[i];
            let curve = Curve::Line { origin: corners[i], direction: way.unit().unwrap() };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        })
        .collect();
    Sheet::flat(&Rule::new(t), &Frame::WORLD, &[border]).unwrap()
}

fn way(degrees: f64) -> Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Vec2::new(cos, sin)
}

#[test]
fn punch_cases() {
    judged::compare("sheet-metal-punch", |case| {
        let v = case.list("sizes");
        let punch = match case.word("punch") {
            "Round" => Punch::Round { radius: v[0] },
            "Slot" => Punch::Slot { length: v[0], width: v[1] },
            "Rectangle" => Punch::Rectangle { length: v[0], width: v[1], corner: v[2] },
            "Regular" => Punch::Regular { sides: v[0] as u32, radius: v[1] },
            _ => Punch::Flattened { radius: v[0], flat: v[1] },
        };
        let ([x, y], counts) = (case.two("at"), case.two("counts").map(|n| n as usize));
        let along = way(case.number("rows_way"));
        let places = rows(Vec2::new(x, y), along, case.two("steps"), counts, case.number("shifted") > 0.0)?;
        let sheet = plate(case.number("t")).punch(&punch, &places, way(case.number("way")))?;
        let mut shapes = Shapes::default();
        let body = sheet.body(&mut shapes)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn punches_that_cannot_be_made() {
    let (sheet, along) = (plate(2.0), Vec2::new(1.0, 0.0));
    let at = [Vec2::new(50.0, 30.0)];
    for wrong in [
        Punch::Round { radius: 0.0 },
        Punch::Round { radius: f64::NAN },
        Punch::Slot { length: 8.0, width: 8.0 },
        Punch::Rectangle { length: 10.0, width: 6.0, corner: 3.5 },
        Punch::Rectangle { length: 10.0, width: 6.0, corner: -1.0 },
        Punch::Regular { sides: 2, radius: 5.0 },
        Punch::Flattened { radius: 5.0, flat: 5.0 },
    ] {
        assert!(sheet.punch(&wrong, &at, along).is_err(), "{wrong:?}");
    }
    assert!(sheet.punch(&Punch::Round { radius: 3.0 }, &at, Vec2::ZERO).is_err(), "no direction");
    // A row of tools that cuts the plate in two
    let across = rows(Vec2::new(50.0, 0.0), Vec2::new(0.0, 1.0), [5.0, 1.0], [13, 1], false).unwrap();
    assert!(sheet.punch(&Punch::Round { radius: 4.0 }, &across, along).is_err(), "two pieces");
    assert!(rows(at[0], along, [f64::INFINITY, 1.0], [2, 2], false).is_err());
    assert!(rows(at[0], along, [1.0, 1.0], [usize::MAX, 2], false).is_err());
}
