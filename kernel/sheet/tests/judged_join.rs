// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Two sheets joined by a bend, and notches as marks, against OpenCascade, OpenSCAD and the volume by hand
//! (`cases/judged/sheet-metal-join.txt`).

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use geom::{Curve, Frame, Segment};
use judged::Case;
use num::{Result, Vec2, Vec3};
use sheet::*;

fn rectangle(x: [f64; 2], y: [f64; 2]) -> area2d::Border {
    let corners = [(x[0], y[0]), (x[1], y[0]), (x[1], y[1]), (x[0], y[1])];
    let at = |i: usize| Vec3::new(corners[i % 4].0, corners[i % 4].1, 0.0);
    (0..4)
        .map(|i| {
            let way = at(i + 1) - at(i);
            let curve = Curve::Line { origin: at(i), direction: way.unit().unwrap() };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        })
        .collect()
}

fn rule(case: &Case) -> Rule {
    Rule { radius: case.number("r"), allowance: Allowance::K(case.number("k")), ..Rule::new(case.number("t")) }
}

/// The plate of 60 x 40 with a flange at x = 60, notched.
fn marked(case: &Case) -> Result<Sheet> {
    let sheet = Sheet::flat(&rule(case), &Frame::WORLD, &[rectangle([0.0, 60.0], [0.0, 40.0])])?;
    let edge = sheet.edge_near(Vec3::new(60.0, 20.0, 1.0))?;
    let flange = Flange { angle: case.number("angle").to_radians(), ..Flange::new(case.number("height")) };
    let [width, depth] = case.two("notch");
    sheet.flange(&edge, &flange)?.notched(width, depth)
}

/// The two sheets of a case and the edges that are joined.
fn pair(case: &Case) -> Result<(Sheet, Edge, Sheet, Edge)> {
    let rule = rule(case);
    let t = rule.thickness;
    let (angle, cross, far) = (case.number("angle").to_radians(), case.number("cross"), case.number("far"));
    let (first, second) = (case.two("first"), case.two("second"));
    let (own, edge) = (case.number("own"), case.number("edge"));
    let one = Sheet::flat(&rule, &Frame::WORLD, &[rectangle([0.0, own], first)])?;
    let one_edge = one.edge_near(Vec3::new(own, (first[0] + first[1]) / 2.0, t / 2.0))?;
    // The second sheet: x leads from the crossing line along it, z from its underside to its upper side
    let turned = case.number("turned") > 0.0;
    let x = Vec3::new(angle.cos(), 0.0, angle.sin());
    let normal = Vec3::new(-angle.sin(), 0.0, angle.cos());
    let side = if turned { -1.0 } else { 1.0 };
    let origin = Vec3::new(cross, 0.0, 0.0) + normal * if turned { t } else { 0.0 };
    let place = Frame { origin, x, y: Vec3::Y * side, z: normal * side };
    let across = if turned { [-second[1], -second[0]] } else { second };
    let mut two = Sheet::flat(&rule, &place, &[rectangle([edge, far], across)])?;
    let bent = case.list("bent");
    if bent.len() == 3 {
        let fold = Fold {
            panel: 0,
            at: Vec2::new(bent[0], 0.0),
            along: Vec2::new(0.0, -1.0),
            angle: bent[1].to_radians() * side,
            radius: Some(bent[2]),
            line: FoldLine::Start,
        };
        two = two.fold(&fold)?;
    }
    let middle = (second[0] + second[1]) / 2.0;
    let near = Vec3::new(cross, middle, 0.0) + x * edge + normal * (t / 2.0);
    let two_edge = two.edge_near(near)?;
    Ok((one, one_edge, two, two_edge))
}

fn joined(case: &Case) -> Result<Sheet> {
    let (one, one_edge, two, two_edge) = pair(case)?;
    one.joined_by_bend(&one_edge, &two, &two_edge, Some(case.number("r")))
}

#[test]
fn join() {
    judged::compare("sheet-metal-join", |case| {
        let mut shapes = Shapes::default();
        let body = if case.name.starts_with("marks") {
            let sheet = marked(case)?;
            if case.word("state") == "flat" { sheet.flat_body(&mut shapes)? } else { sheet.body(&mut shapes)? }
        } else {
            joined(case)?.body(&mut shapes)?
        };
        ours::body(&shapes, &body)
    });
}

#[test]
fn what_a_join_refuses() {
    let rule = Rule::new(2.0);
    let plate =
        |place: &Frame, t: f64| Sheet::flat(&Rule::new(t), place, &[rectangle([0.0, 30.0], [0.0, 30.0])]).unwrap();
    let one = plate(&Frame::WORLD, rule.thickness);
    let edge = one.edge_near(Vec3::new(30.0, 15.0, 1.0)).unwrap();
    // Parallel planes, another thickness, edges that do not run along the line of crossing
    let high = Frame { origin: Vec3::new(40.0, 0.0, 10.0), ..Frame::WORLD };
    let wall = Frame { origin: Vec3::new(40.0, 0.0, 0.0), x: Vec3::Z, y: Vec3::Y, z: -Vec3::X };
    let twisted = Frame { origin: Vec3::new(40.0, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    for (place, t, near) in [
        (high, 2.0, Vec3::new(40.0, 15.0, 11.0)),
        (wall, 3.0, Vec3::new(38.5, 15.0, 0.0)),
        (twisted, 2.0, Vec3::new(41.0, 0.0, 15.0)),
    ] {
        let other = plate(&place, t);
        let found = other.edge_near(near).unwrap();
        assert!(one.joined_by_bend(&edge, &other, &found, None).is_err(), "{place:?} {t}");
    }
    // No bend goes on from an edge that is bent already
    let flange = one.flange(&edge, &Flange::new(20.0)).unwrap();
    let other = plate(&wall, 2.0);
    let found = other.edge_near(Vec3::new(39.0, 15.0, 0.0)).unwrap();
    assert!(flange.joined_by_bend(&edge, &other, &found, None).is_err());
    assert!(one.notched(0.0, 1.0).is_err() && one.notched(1.0, f64::NAN).is_err());
}
