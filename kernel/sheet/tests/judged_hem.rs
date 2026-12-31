// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Hems against OpenCascade, OpenSCAD and the volume by hand (`cases/judged/sheet-metal-hem.txt`), and what a hem has
//! to refuse.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use area2d::Border;
use body::Shapes;
use geom::{Curve, Frame, Segment};
use num::{Result, Vec2, Vec3};
use sheet::*;

fn rectangle(wide: f64, deep: f64) -> Border {
    let corners = [(0.0, 0.0), (wide, 0.0), (wide, deep), (0.0, deep)];
    let at = |i: usize| Vec3::new(corners[i % 4].0, corners[i % 4].1, 0.0);
    (0..4)
        .map(|i| {
            let way = at(i + 1) - at(i);
            let curve = Curve::Line { origin: at(i), direction: way.unit().unwrap() };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        })
        .collect()
}

#[test]
fn hem_cases() {
    judged::compare("sheet-metal-hem", |case| {
        let [wide, deep] = case.two("plate");
        let sheet = Sheet::flat(&Rule::new(case.number("t")), &Frame::WORLD, &[rectangle(wide, deep)])?;
        let edge = sheet.edge_at(Vec2::new(wide, deep / 2.0))?;
        let v = case.list("sizes");
        let hem = match case.word("hem") {
            "Flat" => Hem::Flat { length: v[0], gap: v[1] },
            "Open" => Hem::Open { radius: v[0], length: v[1] },
            "Rolled" => Hem::Rolled { radius: v[0], angle: v[1].to_radians() },
            "Teardrop" => Hem::Teardrop { radius: v[0], length: v[1], gap: v[2] },
            "Rope" => Hem::Rope { radius: v[0], length: v[1], foot: v[2], gap: v[3] },
            _ => Hem::Double { length: v[0], inner: v[1], gap: v[2] },
        };
        let lean = case.two("lean");
        let place = HemPlace {
            up: case.word("up") == "1",
            position: if case.word("position") == "Adjacent" { Position::Adjacent } else { Position::Tangent },
            extent: if case.word("extent") == "Middle" { Extent::Middle(case.number("by")) } else { Extent::Full },
            relief: None,
            lean: [lean[0].to_radians(), lean[1].to_radians()],
        };
        let mut shapes = Shapes::default();
        let body = sheet.hem(&edge, &hem, &place)?.body(&mut shapes)?;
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
fn hems_that_cannot_be_made() {
    let sheet = Sheet::flat(&Rule::new(1.0), &Frame::WORLD, &[rectangle(40.0, 30.0)]).unwrap();
    let edge = sheet.edge_at(Vec2::new(40.0, 15.0)).unwrap();
    let make = |hem: Hem| sheet.hem(&edge, &hem, &HemPlace::default());
    // Twice the radius is 6 mm above the sheet, and a leg of 2 mm cannot come down that far
    refused(make(Hem::Teardrop { radius: 3.0, length: 2.0, gap: 0.5 }), "a teardrop that cannot reach");
    refused(
        make(Hem::Rope { radius: 5.0, length: 8.0, foot: 4.0, gap: 11.0 }),
        "a rope hem whose gap is above its loop",
    );
    refused(make(Hem::Flat { length: 8.0, gap: -0.1 }), "a gap below 0");
    refused(make(Hem::Flat { length: 0.0, gap: 0.5 }), "a leg without length");
    refused(make(Hem::Open { radius: 0.0, length: 5.0 }), "an open hem without a radius");
    refused(make(Hem::Rolled { radius: 3.0, angle: 0.0 }), "a roll by nothing");
    // A roll by a whole turn runs into the sheet
    let roll = make(Hem::Rolled { radius: 3.0, angle: 6.2 });
    let body = roll.and_then(|sheet| sheet.body(&mut Shapes::default()).map(|_| sheet));
    refused(body, "a roll into the sheet");
}
