// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flanges against OpenCascade, OpenSCAD and the volume by hand (`cases/judged/sheet-metal-flange.txt`), and what a
//! flange has to refuse. OpenCascade has no flange operation, so the refusals are tested here.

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

fn polygon(corners: &[Vec2]) -> Border {
    let at = |i: usize| Vec3::new(corners[i % corners.len()].x, corners[i % corners.len()].y, 0.0);
    (0..corners.len())
        .map(|i| {
            let way = at(i + 1) - at(i);
            let curve = Curve::Line { origin: at(i), direction: way.unit().unwrap() };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        })
        .collect()
}

/// Clockwise, as a hole.
fn disc(centre: Vec2, radius: f64) -> Border {
    let frame = Frame { origin: Vec3::new(centre.x, centre.y, 0.0), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: std::f64::consts::TAU, end: 0.0 })]
}

fn has(case: &Case, name: &str) -> Option<Vec<Vec<f64>>> {
    // `Case` has no way to ask; these parameters stand only in the cases that are named here.
    let named: &[&str] = match name {
        "holes" => &["holes_and_round_corners", "far_from_origin", "flat_slanted_holes"],
        "window" => &["hole_edge", "flat_round_corners", "flat_far", "flat_tiny_on_huge"],
        "round" => &["holes_and_round_corners", "flat_round_corners"],
        _ => &["leaning_sides"],
    };
    named.contains(&case.name.as_str()).then(|| case.rows(name))
}

fn rule(case: &Case) -> Rule {
    let t = case.number("t");
    Rule { radius: case.number("r"), ..Rule::new(t) }
}

fn outline(case: &Case) -> Vec<Vec2> {
    case.rows("outline").iter().map(|p| Vec2::new(p[0], p[1])).collect()
}

fn plate(case: &Case, rule: &Rule) -> Result<Sheet> {
    let mut borders = vec![polygon(&outline(case))];
    for row in has(case, "holes").unwrap_or_default() {
        borders.push(disc(Vec2::new(row[0], row[1]), row[2]));
    }
    if let Some(window) = has(case, "window") {
        let [x0, y0, x1, y1] = [window[0][0], window[0][1], window[0][2], window[0][3]];
        let corners = [(x0, y0), (x0, y1), (x1, y1), (x1, y0)].map(|(x, y)| Vec2::new(x, y));
        borders.push(polygon(&corners));
    }
    let sheet = Sheet::flat(rule, &Frame::WORLD, &borders)?;
    match has(case, "round") {
        Some(radius) => sheet.round_corners(&outline(case), radius[0][0]),
        None => Ok(sheet),
    }
}

fn flange(case: &Case) -> Flange {
    let by = case.list("by");
    let extent = match case.word("extent") {
        "Middle" => Extent::Middle(by[0]),
        "Offsets" => Extent::Offsets(by[0], by[1]),
        _ => Extent::Full,
    };
    let datum = match case.word("datum") {
        "Outer" => Datum::Outer,
        "Inner" => Datum::Inner,
        _ => Datum::Leg,
    };
    let position = match case.word("position") {
        "Inside" => Position::Inside,
        "Outside" => Position::Outside,
        "Adjacent" => Position::Adjacent,
        _ => Position::Tangent,
    };
    let size = case.list("relief_size");
    let shape = match case.word("relief") {
        "Round" => ReliefShape::Round,
        "Pointed" => ReliefShape::Pointed,
        _ => ReliefShape::Straight,
    };
    let lean = has(case, "lean").map_or([0.0; 2], |rows| [rows[0][0].to_radians(), rows[0][1].to_radians()]);
    Flange {
        angle: case.number("angle").to_radians(),
        datum,
        position,
        extent,
        relief: Some(Relief { shape, width: size[0], depth: size[1] }),
        lean,
        ..Flange::new(case.number("height"))
    }
}

fn one(case: &Case) -> Result<Sheet> {
    let sheet = plate(case, &rule(case))?;
    let edge = case.list("edge");
    let middle = Vec2::new((edge[0] + edge[2]) / 2.0, (edge[1] + edge[3]) / 2.0);
    sheet.flange(&sheet.edge_at(middle)?, &flange(case))
}

fn tray(case: &Case) -> Result<Sheet> {
    let rule = Rule { radius: case.number("r"), gap: case.number("gap"), ..Rule::new(case.number("t")) };
    let corners = outline(case);
    let sheet = Sheet::flat(&rule, &Frame::WORLD, &[polygon(&corners)])?;
    let middles = (0..corners.len()).map(|i| (corners[i] + corners[(i + 1) % corners.len()]) * 0.5);
    let edges = middles.map(|p| sheet.edge_at(p)).collect::<Result<Vec<_>>>()?;
    let corner = match case.word("corner") {
        "Meet" => Some(Corner::Meet { gap: rule.gap }),
        "Overlap" => Some(Corner::Overlap { gap: rule.gap, share: case.number("share") }),
        _ => None,
    };
    let relief = match case.word("relief_corner") {
        "Square" => CornerRelief::Square(case.number("size")),
        "Round" => CornerRelief::Round(case.number("size")),
        _ => CornerRelief::Plain,
    };
    let datum = if case.word("datum") == "Leg" { Datum::Leg } else { Datum::Outer };
    let position = if case.word("position") == "Adjacent" { Position::Adjacent } else { Position::Inside };
    let flange =
        Flange { angle: case.number("angle").to_radians(), datum, position, ..Flange::new(case.number("height")) };
    sheet.flanges(&edges, &flange, corner, relief)
}

#[test]
fn flange_cases() {
    judged::compare("sheet-metal-flange", |case| {
        let is_tray = case.name.starts_with("tray") || case.name == "hexagon";
        let sheet = if case.name.starts_with("flat") {
            plate(case, &Rule::new(case.number("t")))?
        } else if is_tray {
            tray(case)?
        } else {
            one(case)?
        };
        let mut shapes = Shapes::default();
        let body = sheet.body(&mut shapes)?;
        ours::body(&shapes, &body)
    });
}

fn refused<T>(result: Result<T>, what: &str) {
    match result {
        Ok(_) => panic!("{what} was made"),
        Err(error) => assert!(
            matches!(error.fault, num::Fault::Refused | num::Fault::Argument),
            "{what}: not refused but {error}"
        ),
    }
}

#[test]
fn flanges_that_cannot_be_made() {
    let rule = Rule { radius: 3.0, ..Rule::new(2.0) };
    let points = [(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)].map(|(x, y)| Vec2::new(x, y));
    let sheet = Sheet::flat(&rule, &Frame::WORLD, &[polygon(&points)]).unwrap();
    let edge = sheet.edge_at(Vec2::new(60.0, 20.0)).unwrap();
    // Measured outside, 4 mm ends within a bend with an outer radius of 5 mm
    refused(sheet.flange(&edge, &Flange::new(4.0)), "a height inside the bend");
    refused(
        sheet.flange(&edge, &Flange { extent: Extent::Middle(0.0), ..Flange::new(20.0) }),
        "a flange without width",
    );
    // A bend within the sheet with no width of the relief beside it
    let relief = Some(Relief { shape: ReliefShape::Straight, width: 0.0, depth: 0.0 });
    let middle = Flange { extent: Extent::Middle(20.0), relief, ..Flange::new(20.0) };
    refused(sheet.flange(&edge, &middle), "a bend within the sheet without a relief");
    // An L: the two sides at its inner corner cannot both get a flange at once
    let l = [(0.0, 0.0), (60.0, 0.0), (60.0, 30.0), (30.0, 30.0), (30.0, 60.0), (0.0, 60.0)];
    let sheet = Sheet::flat(&rule, &Frame::WORLD, &[polygon(&l.map(|(x, y)| Vec2::new(x, y)))]).unwrap();
    let edges = [Vec2::new(45.0, 30.0), Vec2::new(30.0, 45.0)].map(|p| sheet.edge_at(p).unwrap());
    refused(sheet.flanges(&edges, &Flange::new(10.0), None, CornerRelief::Plain), "flanges at an inner corner");
}
