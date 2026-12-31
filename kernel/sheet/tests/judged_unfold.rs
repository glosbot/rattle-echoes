// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Unfolding, half open bends and holes cut into the flat sheet, against OpenCascade, OpenSCAD and formulas
//! (`cases/judged/sheet-metal-unfold.txt`).

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours};
use num::{Result, Vec2, Vec3};
use sheet::*;

fn polygon(corners: &[(f64, f64)]) -> area2d::Border {
    let at = |i: usize| Vec3::new(corners[i % corners.len()].0, corners[i % corners.len()].1, 0.0);
    (0..corners.len())
        .map(|i| {
            let way = at(i + 1) - at(i);
            let curve = Curve::Line { origin: at(i), direction: way.unit().unwrap() };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        })
        .collect()
}

/// Clockwise, as the hole of an area.
fn round(centre: Vec2, radius: f64) -> area2d::Border {
    let frame = Frame { origin: Vec3::new(centre.x, centre.y, 0.0), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: std::f64::consts::TAU, end: 0.0 })]
}

/// A plate of 60 x 40 with the flanges of the case: rows of side (0 at x = 60, 1 at x = 0), angle and height.
fn bent(case: &Case) -> Result<Sheet> {
    let rule =
        Rule { radius: case.number("r"), allowance: Allowance::K(case.number("k")), ..Rule::new(case.number("t")) };
    let plate = polygon(&[(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)]);
    let mut sheet = Sheet::flat(&rule, &Frame::WORLD, &[plate])?;
    for row in case.rows("flanges") {
        let x = if row[0] == 0.0 { 60.0 } else { 0.0 };
        let edge = sheet.edge_near(Vec3::new(x, 20.0, rule.thickness / 2.0))?;
        let flange = Flange { angle: row[1].to_radians(), ..Flange::new(row[2]) };
        sheet = sheet.flange(&edge, &flange)?;
    }
    let holes: Vec<_> = case.rows("holes").into_iter().filter(|h| h[2] > 0.0).collect();
    for hole in holes {
        sheet = sheet.cut(&[round(Vec2::new(hole[0], hole[1]), hole[2])])?;
    }
    Ok(sheet)
}

#[test]
fn unfold() {
    judged::compare("sheet-metal-unfold", |case| -> Result<Ours> {
        let sheet = bent(case)?;
        if case.name.starts_with("lines") {
            let pattern = sheet.flat_pattern()?;
            let middle: f64 =
                pattern.lines.iter().flat_map(|line| &line.middle).map(|piece| (piece.end - piece.start).abs()).sum();
            let mut values = vec![("area".to_string(), pattern.area), ("middle".to_string(), middle)];
            values.extend(pattern.lines.iter().enumerate().map(|(i, line)| (format!("width{i}"), line.width)));
            return Ok(Ours { values: values.into_iter().map(|(n, x)| (n, vec![x])).collect(), ..Ours::default() });
        }
        let mut shapes = Shapes::default();
        let state = case.word("state").to_string();
        let body = match state.as_str() {
            "flat" => sheet.flat_body(&mut shapes)?,
            "folded" => sheet.body(&mut shapes)?,
            _ => sheet.body_at(&mut shapes, &case.list("state"))?,
        };
        ours::body(&shapes, &body)
    });
}

#[test]
fn what_unfolding_refuses() {
    let plate = polygon(&[(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)]);
    let sheet = Sheet::flat(&Rule::new(2.0), &Frame::WORLD, &[plate]).unwrap();
    let edge = sheet.edge_near(Vec3::new(60.0, 20.0, 1.0)).unwrap();
    let flange = sheet.flange(&edge, &Flange::new(20.0)).unwrap();
    let mut shapes = Shapes::default();
    // No share, too many of them, and shares outside of 0 to 1
    for shares in [vec![], vec![0.5, 0.5], vec![-0.1], vec![1.5], vec![f64::NAN]] {
        assert!(flange.body_at(&mut shapes, &shares).is_err(), "{shares:?}");
    }
    // A cut right through the flat sheet would leave two pieces
    assert!(flange.cut(&[polygon(&[(30.0, -5.0), (31.0, -5.0), (31.0, 45.0), (30.0, 45.0)])]).is_err());
}
