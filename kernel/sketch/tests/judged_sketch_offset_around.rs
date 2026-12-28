// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines around curves and curves to both sides at once against OpenCascade and OpenSCAD: the cases
//! `kernel/cases/judged/sketch-offset-around.txt` and `sketch-offset-both.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
mod offset_rows;
#[path = "../../cases/ours.rs"]
mod ours;

use geom::Curve;
use judged::{Case, Ours};
use num::{Error, Result, Vec3};
use offset_rows::{add, corners, drawn, ellipse, raised, within};
use sketch::{CurveKind, Drawing, Ends, offset_both, outline_around};

/// The curves of a case.
fn old(drawing: &mut Drawing, case: &Case) -> Vec<u32> {
    if case.name == "ellipse" {
        ellipse(drawing, case.list("ellipse").try_into().expect("four numbers"))
    } else {
        drawn(drawing, &case.rows("path"), case.number("closed") != 0.0)
    }
}

fn towards(case: &Case) -> Vec3 {
    let [x, y] = case.two("towards");
    Vec3::new(x, y, 0.0)
}

fn ends(case: &Case) -> Ends {
    match case.word("ends") {
        "flat" => Ends::Flat,
        "round" => Ends::Round,
        "square" => Ends::Square,
        other => panic!("{}: what are {other} ends?", case.name),
    }
}

/// The two places where the curves of a list begin and end: those that only one of them has.
fn free_ends(drawing: &Drawing, curves: &[u32]) -> Result<[Vec3; 2]> {
    let mut places = Vec::new();
    for &curve in curves {
        let segment = drawing.segment(curve)?;
        places.extend([segment.start_point(), segment.end_point()]);
    }
    let alone = |p: &Vec3| places.iter().filter(|q| (**q - *p).length() < 1e-6).count() == 1;
    let found: Vec<Vec3> = places.iter().copied().filter(alone).collect();
    found.try_into().map_err(|found: Vec<Vec3>| Error::broken(format!("one open run has {} ends", found.len())))
}

/// Straight lines from the ends of one run to the nearer ends of the other one.
fn across(drawing: &mut Drawing, one: &[u32], other: &[u32]) -> Result<Vec<u32>> {
    let (from, to) = (free_ends(drawing, one)?, free_ends(drawing, other)?);
    let straight = (from[0] - to[0]).length() + (from[1] - to[1]).length();
    let crossed = (from[0] - to[1]).length() + (from[1] - to[0]).length();
    let to = if straight <= crossed { to } else { [to[1], to[0]] };
    let line = |i: usize| {
        let (start, end) = (drawing.point(from[i]), drawing.point(to[i]));
        add(drawing, CurveKind::Line { start, end })
    };
    Ok((0..2).map(line).collect())
}

/// How long lines and arcs are together.
fn length(drawing: &Drawing, curves: &[u32]) -> Result<f64> {
    let mut sum = 0.0;
    for &curve in curves {
        let segment = drawing.segment(curve)?;
        let speed = match segment.curve {
            Curve::Line { .. } => 1.0,
            Curve::Circle { radius, .. } => radius,
            _ => return Err(Error::broken("a curve that is no line and no arc")),
        };
        sum += speed * (segment.end - segment.start).abs();
    }
    Ok(sum)
}

#[test]
fn outlines_around() {
    judged::compare("sketch-offset-around", |case| {
        let mut drawing = Drawing::default();
        let old = old(&mut drawing, case);
        let widths = case.two("widths");
        let new = outline_around(&mut drawing, &old, towards(case), widths, corners(case), ends(case))?;
        raised(&within(&drawing, &new)?)
    });
}

#[test]
fn both_sides() {
    judged::compare("sketch-offset-both", |case| -> Result<Ours> {
        let mut drawing = Drawing::default();
        let old = old(&mut drawing, case);
        let [one, other] = offset_both(&mut drawing, &old, towards(case), case.two("widths"), corners(case))?;
        if case.name == "arc_side_vanishes" {
            let lengths = [("near", length(&drawing, &one)?), ("far", length(&drawing, &other)?)];
            return Ok(Ours::numbers(&lengths));
        }
        let mut new = [&one[..], &other[..]].concat();
        if case.number("closed") == 0.0 {
            new.extend(across(&mut drawing, &one, &other)?);
        }
        raised(&within(&drawing, &new)?)
    });
}
