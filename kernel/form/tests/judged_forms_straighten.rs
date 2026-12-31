// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Regular shapes of parts of a cage against OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_straighten.py`.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cage, Onto, Straight, cylindrify, even_spacing, flatten, match_rim, round_loop, smoothen, straighten};
use geom::{Curve, Frame, Segment};
use judged::Case;
use judging::{cage, chosen, smoothed_within, vector};
use num::{Result, Vec3};

fn three(case: &Case, name: &str) -> Vec3 {
    vector(&case.three(name))
}

/// The curve of a case of `match_rim`: an arc of a circle in a level plane, or straight pieces from place to place.
fn curve(case: &Case) -> Vec<Segment> {
    if case.word("curve") == "circle" {
        let [start, end] = case.two("angles").map(f64::to_radians);
        let frame = Frame { origin: three(case, "centre"), ..Frame::WORLD };
        return vec![Segment { curve: Curve::Circle { frame, radius: case.number("radius") }, start, end }];
    }
    let way: Vec<Vec3> = case.rows("way").iter().map(|p| vector(p)).collect();
    way.windows(2)
        .map(|pair| {
            let d = pair[1] - pair[0];
            let line = Curve::Line { origin: pair[0], direction: d / d.length() };
            Segment { curve: line, start: 0.0, end: d.length() }
        })
        .collect()
}

fn made(case: &Case, start: &Cage) -> Result<Cage> {
    let points = || chosen(case, "chosen");
    let flag = |name| case.number(name) != 0.0;
    match case.word("how") {
        "flatten" => {
            let onto = match case.word("onto") {
                "fit" => Onto::Fit,
                _ => {
                    let normal = three(case, "normal");
                    // A frame for the plane; a normal of no length is handed on as it is
                    let frame = Frame::new(three(case, "origin"), normal, Vec3::X);
                    Onto::Plane(frame.unwrap_or(Frame { z: normal, ..Frame::WORLD }))
                }
            };
            flatten(start, &points(), onto)
        }
        "straighten" => {
            let line = match case.word("line") {
                "fit" => Straight::Fit,
                _ => Straight::Through { origin: three(case, "origin"), direction: three(case, "direction") },
            };
            straighten(start, &points(), line, flag("even"))
        }
        "cylindrify" => {
            let axis = three(case, "axis");
            let origin = three(case, "origin");
            let frame = Frame::new(origin, axis, Vec3::X).unwrap_or(Frame { origin, z: axis, ..Frame::WORLD });
            let radius = case.number("radius");
            cylindrify(start, &points(), &frame, (radius != 0.0).then_some(radius))
        }
        "round_loop" => round_loop(start, &points()),
        "smoothen" => smoothen(start, &points(), case.number("strength"), case.number("rounds") as u32, flag("keep")),
        "even_spacing" => even_spacing(start, &chosen(case, "chain")),
        "match_rim" => match_rim(start, &chosen(case, "rim"), &curve(case)),
        other => panic!("{other} is nothing of this file"),
    }
}

#[test]
fn forms_straighten() {
    judged::compare("forms_straighten", |case| smoothed_within(&made(case, &cage(case)?)?, 0.00005));
}
