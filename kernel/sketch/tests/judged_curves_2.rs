// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a program asks about drawn curves, against `cases/judged/curves-2_ask.txt`.

#[path = "../../cases/judged.rs"]
mod judged;

use judged::{Ours, compare};
use num::{Result, Vec3};
use sketch::{Curve, CurveKind, Drawing, ask};

fn at(row: &[f64]) -> Vec3 {
    Vec3::new(row[0], row[1], row[2])
}

#[test]
fn curves_2_ask() {
    compare("curves-2_ask", |case| -> Result<Ours> {
        let mut drawing = Drawing::default();
        let n: Vec<u32> = case.rows("points").iter().map(|row| drawing.point(at(row))).collect();
        let radii = case.two("radii");
        let kind = match case.word("kind") {
            "control" => CurveKind::Control {
                points: n,
                degree: case.number("degree") as usize,
                closed: case.number("closed") == 1.0,
            },
            "line" => CurveKind::Line { start: n[0], end: n[1] },
            "arc" => CurveKind::Arc { centre: n[0], start: n[1], end: n[2] },
            "circle" => CurveKind::Circle { centre: n[0], radius: radii[0] },
            _ => CurveKind::Ellipse { centre: n[0], major: Vec3::new(radii[0], 0.0, 0.0), minor: radii[1], ends: None },
        };
        drawing.curves.push(Curve { kind, construction: false, reference: false });
        let (mut nearest, mut distance) = (Vec::new(), Vec::new());
        for row in case.rows("ask") {
            let (place, far) = ask::nearest(&drawing, 0, at(&row))?;
            nearest.extend([place.x, place.y, place.z]);
            distance.push(far);
        }
        let (place, way) = ask::place(&drawing, 0, case.number("along"))?;
        let values = vec![
            ("length".into(), vec![ask::length(&drawing, 0)?]),
            ("nearest".into(), nearest),
            ("distance".into(), distance),
            ("place".into(), vec![place.x, place.y, place.z]),
            ("way".into(), vec![way.x, way.y, way.z]),
        ];
        Ok(Ours { values, ..Ours::default() })
    });
}
