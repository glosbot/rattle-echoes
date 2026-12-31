// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pressed forms against OpenCascade, OpenSCAD and the volume by hand (`cases/judged/sheet-metal-form.txt`), on a plate
//! and on the leg of a fold and of a flange.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use area2d::Border;
use body::Shapes;
use geom::{Curve, Frame, Segment};
use judged::Case;
use num::{Result, Vec2, Vec3};
use sheet::*;

fn plate(case: &Case) -> Result<Sheet> {
    let [long, deep] = case.two("size");
    let at = [Vec3::ZERO, Vec3::new(long, 0.0, 0.0), Vec3::new(long, deep, 0.0), Vec3::new(0.0, deep, 0.0)];
    let outline: Border = (0..4)
        .map(|i| {
            let way = at[(i + 1) % 4] - at[i];
            let curve = Curve::Line { origin: at[i], direction: way.unit().unwrap() };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        })
        .collect();
    Sheet::flat(&Rule::new(case.number("t")), &Frame::WORLD, &[outline])
}

fn kind(row: &[f64]) -> FormKind {
    let [a, b, c, d] = [row[5], row[6], row[7], row[8]];
    match row[0] as i32 {
        0 => FormKind::Louvre { length: a, width: b, height: c },
        1 => FormKind::Bead { length: a, width: b, height: c },
        2 => FormKind::Bridge { length: a, width: b, height: c },
        3 => FormKind::Dimple { radius: a, height: b, angle: c.to_radians(), hole: d },
        _ => FormKind::Collar { radius: a, wall: b, height: c },
    }
}

/// The sheet of a case: a plate, a plate with a fold, or one with a flange, and the forms on its panels.
fn pressed(case: &Case) -> Result<Sheet> {
    let how = case.word("how");
    let bend = case.list("bend");
    let [at, angle, radius, length] = [bend[0], bend[1], bend[2], bend[3]];
    let [long, deep] = case.two("size");
    let t = case.number("t");
    let mut sheet = plate(case)?;
    // Where in the flat pattern the second panel lies
    let mut leg = f64::INFINITY;
    if how == "fold" {
        leg = at;
        sheet = sheet.fold(&Fold {
            panel: 0,
            at: Vec2::new(at, 0.0),
            along: Vec2::new(0.0, -1.0),
            angle: angle.to_radians(),
            radius: Some(radius),
            line: FoldLine::Middle,
        })?;
    } else if how == "flange" {
        leg = long - radius - t;
        let edge = sheet.edge_near(Vec3::new(long, deep / 2.0, t / 2.0))?;
        sheet = sheet.flange(&edge, &Flange { radius: Some(radius), ..Flange::new(length) })?;
    }
    let forms: Vec<Form> = case
        .rows("forms")
        .iter()
        .map(|row| {
            let (sin, cos) = row[3].to_radians().sin_cos();
            let panel = usize::from(row[1] >= leg);
            Form {
                panel,
                at: Vec2::new(row[1], row[2]),
                along: Vec2::new(cos, sin),
                up: row[4] != 0.0,
                kind: kind(row),
            }
        })
        .collect();
    sheet.press(&forms)
}

#[test]
fn forms() {
    judged::compare("sheet-metal-form", |case| -> Result<_> {
        let mut shapes = Shapes::default();
        let body = pressed(case)?.body(&mut shapes)?;
        ours::body(&shapes, &body)
    });
}
