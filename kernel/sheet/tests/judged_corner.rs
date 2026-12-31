// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rounded and bevelled corners and walls closed at a corner, against OpenCascade, OpenSCAD and formulas
//! (`cases/judged/sheet-metal-corner.txt`).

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

fn points(rows: Vec<Vec<f64>>) -> Vec<Vec2> {
    rows.into_iter().map(|p| Vec2::new(p[0], p[1])).collect()
}

fn plate(rule: &Rule) -> Result<Sheet> {
    let corners = [(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)].map(|(x, y)| Vec2::new(x, y));
    Sheet::flat(rule, &Frame::WORLD, &[polygon(&corners)])
}

fn changed(sheet: &Sheet, case: &Case, corners: &[Vec2]) -> Result<Sheet> {
    let size = case.list("size");
    if case.word("how") == "round" {
        sheet.round_corners(corners, size[0])
    } else {
        sheet.bevel_corners(corners, [size[0], size[1]])
    }
}

/// A flat plate or one with a flange whose far corners are changed.
fn outline(case: &Case) -> Result<Sheet> {
    let t = case.number("t");
    let flange = case.list("flange");
    if flange.len() == 1 {
        let outline = polygon(&points(case.rows("outline")));
        let sheet = Sheet::flat(&Rule::new(t), &Frame::WORLD, &[outline])?;
        return changed(&sheet, case, &points(case.rows("corners")));
    }
    let rule = Rule { radius: case.number("r"), allowance: Allowance::K(case.number("k")), ..Rule::new(t) };
    let sheet = plate(&rule)?;
    let edge = sheet.edge_near(Vec3::new(60.0, 20.0, t / 2.0))?;
    let sheet = sheet.flange(&edge, &Flange { angle: flange[0].to_radians(), ..Flange::new(flange[1]) })?;
    let far = sheet.flat_pattern()?.high.x;
    let corners: Vec<Vec2> = sheet.corners()?.into_iter().filter(|p| (p.x - far).abs() < 1e-6).collect();
    changed(&sheet, case, &corners)
}

/// Two walls at x = 60 and y = 0, made open and then closed in the order of the case.
fn walls(case: &Case) -> Result<Sheet> {
    let t = case.number("t");
    let rule = Rule { radius: case.number("r"), allowance: Allowance::K(case.number("k")), ..Rule::new(t) };
    let sheet = plate(&rule)?;
    let edges = [sheet.edge_near(Vec3::new(60.0, 20.0, t / 2.0))?, sheet.edge_near(Vec3::new(30.0, 0.0, t / 2.0))?];
    let flange = Flange { angle: case.number("angle").to_radians(), ..Flange::new(case.number("height")) };
    let open = sheet.flanges(&edges, &flange, None, CornerRelief::Plain)?;
    let count = open.panels().len();
    // The side of each wall towards the corner: it runs across its bend, and lies nearest to the other wall
    let side = |panel: usize, across: Vec2, way: Vec2| -> Edge {
        let edges = open.edges().unwrap().into_iter().filter(|edge| edge.panel == panel);
        let across = edges.filter(|edge| (edge.end - edge.start).unit().unwrap().dot(across).abs() < 0.5);
        let value = |edge: &Edge| (edge.start + edge.end).dot(way);
        across.min_by(|a, b| value(a).total_cmp(&value(b))).unwrap()
    };
    let one = side(count - 2, Vec2::new(0.0, 1.0), Vec2::new(0.0, 1.0));
    let two = side(count - 1, Vec2::new(1.0, 0.0), Vec2::new(-1.0, 0.0));
    let (gap, share) = (case.number("gap"), case.number("share"));
    let corner = if case.word("kind") == "meet" { Corner::Meet { gap } } else { Corner::Overlap { gap, share } };
    let (first, second) = if case.number("order") > 0.0 { (two, one) } else { (one, two) };
    open.close_corner(&first, &second, &corner)
}

#[test]
fn corner() {
    judged::compare("sheet-metal-corner", |case| {
        let is_wall = ["meet", "overlap"].iter().any(|word| case.name.starts_with(word));
        let sheet = if is_wall { walls(case)? } else { outline(case)? };
        let mut shapes = Shapes::default();
        let body = sheet.body(&mut shapes)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn what_corners_refuse() {
    let sheet = plate(&Rule::new(2.0)).unwrap();
    let corner = [Vec2::new(60.0, 40.0)];
    for radius in [0.0, -1.0, f64::NAN, 45.0] {
        assert!(sheet.round_corners(&corner, radius).is_err(), "{radius}");
    }
    assert!(sheet.bevel_corners(&corner, [0.0, 3.0]).is_err());
    assert!(sheet.bevel_corners(&corner, [70.0, 3.0]).is_err());
    assert!(sheet.round_corners(&[Vec2::new(30.0, 0.0)], 3.0).is_err(), "no corner there");
    assert!(sheet.round_corners(&[corner[0], corner[0]], 3.0).is_err(), "one corner twice");
    let edges =
        [sheet.edge_near(Vec3::new(60.0, 20.0, 1.0)).unwrap(), sheet.edge_near(Vec3::new(30.0, 0.0, 1.0)).unwrap()];
    let open = sheet.flanges(&edges, &Flange::new(20.0), None, CornerRelief::Plain).unwrap();
    let free = open.edges().unwrap();
    let count = open.panels().len();
    let one = *free.iter().find(|edge| edge.panel == count - 2).unwrap();
    let two = *free.iter().find(|edge| edge.panel == count - 1).unwrap();
    for wrong in
        [Corner::Meet { gap: 0.0 }, Corner::Overlap { gap: 0.0, share: 1.0 }, Corner::Overlap { gap: 0.5, share: 1.5 }]
    {
        assert!(open.close_corner(&one, &two, &wrong).is_err(), "{wrong:?}");
    }
    assert!(open.close_corner(&one, &one, &Corner::Meet { gap: 1.0 }).is_err(), "one wall alone has no corner");
}
