// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Folds and jogs against OpenCascade, OpenSCAD and the volume by hand (`cases/judged/sheet-metal-fold.txt`).

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use geom::{Curve, Frame, Segment};
use judged::Case;
use num::{Result, Vec2, Vec3};
use sheet::*;

fn polygon(corners: &[Vec2]) -> area2d::Border {
    let at = |i: usize| Vec3::new(corners[i % corners.len()].x, corners[i % corners.len()].y, 0.0);
    (0..corners.len())
        .map(|i| {
            let way = at(i + 1) - at(i);
            let curve = Curve::Line { origin: at(i), direction: way.unit().unwrap() };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        })
        .collect()
}

fn outline(case: &Case) -> area2d::Border {
    polygon(&case.rows("outline").iter().map(|p| Vec2::new(p[0], p[1])).collect::<Vec<_>>())
}

/// A table with the same value for every radius and angle that is asked for.
fn table(kind: TableKind, value: f64) -> Allowance {
    let values = vec![vec![value; 2]; 2];
    Allowance::Table(BendTable { kind, radii: vec![0.0, 20.0], angles: vec![0.1, 3.1], values })
}

fn rule(case: &Case) -> Rule {
    let value = case.number("value");
    let allowance = match case.word("rule") {
        "din" => Allowance::Din6935,
        "allowance" => table(TableKind::Allowance, value),
        "deduction" => table(TableKind::Deduction, value),
        _ => Allowance::K(value),
    };
    Rule { radius: case.number("r"), allowance, ..Rule::new(case.number("t")) }
}

fn plate(case: &Case) -> Result<Sheet> {
    Sheet::flat(&rule(case), &Frame::WORLD, &[outline(case)])
}

fn folded(case: &Case) -> Result<Sheet> {
    let mut sheet = plate(case)?;
    if case.name.starts_with("jog") {
        let row = case.list("jog");
        let jog = Jog {
            panel: 0,
            at: Vec2::new(row[0], row[1]),
            along: Vec2::new(row[2], row[3]),
            height: row[4],
            angle: row[5].to_radians(),
            radius: (row[6] >= 0.0).then_some(row[6]),
        };
        return sheet.jog(&jog);
    }
    for (number, row) in case.rows("folds").into_iter().enumerate() {
        let line = [FoldLine::Middle, FoldLine::Start, FoldLine::End][row[6] as usize];
        let fold = Fold {
            panel: if number == 0 { 0 } else { sheet.panels().len() - 1 },
            at: Vec2::new(row[0], row[1]),
            along: Vec2::new(row[2], row[3]),
            angle: row[4].to_radians(),
            radius: (row[5] >= 0.0).then_some(row[5]),
            line,
        };
        sheet = sheet.fold(&fold)?;
    }
    if case.name.starts_with("hole") {
        let h = case.list("hole");
        let corners = [(h[0], h[1]), (h[2], h[1]), (h[2], h[3]), (h[0], h[3])].map(|(x, y)| Vec2::new(x, y));
        sheet = sheet.cut(&[polygon(&corners)])?;
    }
    Ok(sheet)
}

#[test]
fn folds() {
    judged::compare("sheet-metal-fold", |case| {
        let mut shapes = Shapes::default();
        let body = folded(case)?.body(&mut shapes)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn what_a_fold_refuses() {
    let rule = Rule { radius: 3.0, ..Rule::new(2.0) };
    let corners = [(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)].map(|(x, y)| Vec2::new(x, y));
    let sheet = Sheet::flat(&rule, &Frame::WORLD, &[polygon(&corners)]).unwrap();
    let fold = Fold {
        panel: 0,
        at: Vec2::new(30.0, 0.0),
        along: Vec2::new(0.0, -1.0),
        angle: 1.5,
        radius: None,
        line: FoldLine::Middle,
    };
    // A line beside the plate, at its border, an angle of nothing, no such panel
    for wrong in [
        Fold { at: Vec2::new(90.0, 0.0), ..fold },
        Fold { at: Vec2::new(1.0, 0.0), ..fold },
        Fold { angle: 0.0, ..fold },
        Fold { radius: Some(-1.0), ..fold },
        Fold { panel: 7, ..fold },
        Fold { along: Vec2::ZERO, ..fold },
    ] {
        assert!(sheet.fold(&wrong).is_err(), "{wrong:?}");
    }
    let once = sheet.fold(&fold).unwrap();
    assert!(once.fold(&Fold { along: Vec2::new(1.0, 0.0), at: Vec2::new(0.0, 20.0), ..fold }).is_err());
    let jog = Jog { panel: 0, at: Vec2::new(25.0, 0.0), along: fold.along, height: 3.0, angle: 1.5, radius: None };
    assert!(sheet.jog(&jog).is_err(), "two quarter turns pass 3 mm already");
    assert!(sheet.jog(&Jog { angle: 3.2, height: 9.0, ..jog }).is_err());
}
