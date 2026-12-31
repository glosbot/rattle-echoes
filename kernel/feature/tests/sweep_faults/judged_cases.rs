// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The bodies of this page against OpenCascade, OpenSCAD and formulas: `cases/judges/ops/sweep-faults.py`, which
//! says how paths are written as numbers.

use super::inputs::{through, whole};
use super::shapes::{arc, line, place, ring, vector};
use super::{judged, ours};
use body::Shapes;
use feature::{PathCorners, Pipe, PipeSection, Spring, SpringEnd, Sweep, compression, pipe, sweep};
use geom::{Conic, Frame, Helix, Segment};
use judged::{Case, Ours};
use num::{Result, Vec3};
use sketch::Border;

fn piece(row: &[f64]) -> Result<Segment> {
    let points = |from: usize| -> Vec<Vec3> { row[from..].chunks_exact(3).map(vector).collect() };
    Ok(match row[0] as usize {
        1 => line(points(1)[0], points(1)[1]),
        2 => arc(points(1)[0], points(1)[1], points(1)[2]),
        5 => through(&points(2), row[1] != 0.0),
        6 => Helix::cylinder(Frame::WORLD, row[1], row[2], row[3]).and_then(|helix| helix.segment(1e-5))?,
        7 => Conic::new(vector(&row[1..]), vector(&row[4..]), vector(&row[7..]), row[10])?.segment(),
        8 => whole_of(&points(2)).offset(Vec3::Z, row[1], 1e-4)?,
        other => panic!("no piece {other}"),
    })
}

fn whole_of(points: &[Vec3]) -> Segment {
    let spline = geom::Spline::through_with(points, false, &vec![None; points.len()]).expect("a curve");
    whole(spline)
}

fn path(case: &Case) -> Result<Vec<Segment>> {
    case.rows("path").iter().map(|row| piece(row)).collect()
}

fn corners(case: &Case) -> PathCorners {
    if case.word("corners") == "round" { PathCorners::Rounded } else { PathCorners::Cut }
}

/// The five arcs of the outline, from their numbers.
fn petals(case: &Case) -> Border {
    let [tip, valley] = [case.number("tip"), case.number("valley")];
    let count = case.number("count") as u32;
    let step = std::f64::consts::TAU / f64::from(count);
    let at = |radius: f64, angle: f64| Vec3::new(radius * angle.cos(), radius * angle.sin(), 0.0);
    let petal = |i: u32| {
        let from = step * f64::from(i);
        (i, arc(at(valley, from), at(tip, from + step / 2.0), at(valley, from + step)))
    };
    (0..count).map(petal).collect()
}

fn swept(shapes: &mut Shapes, case: &Case) -> Result<body::Body> {
    let way = path(case)?;
    let solid = case.number("solid") != 0.0;
    let borders: Vec<Border> = if case.name.starts_with("five_arcs") {
        vec![petals(case)]
    } else {
        case.rows("rings").iter().enumerate().map(|(k, row)| ring(row, k > 0)).collect()
    };
    let step = Sweep {
        place: place(&case.list("place")),
        borders: &borders,
        path: &way,
        keeps_direction: case.number("kept") != 0.0,
        twist: case.number("twist").to_radians(),
        scale: case.number("scale"),
        solid,
    };
    sweep(shapes, &step)
}

fn piped(shapes: &mut Shapes, case: &Case) -> Result<body::Body> {
    let way = path(case)?;
    let wall = case.number("wall");
    let step = Pipe {
        path: &way,
        section: PipeSection::Round,
        size: case.number("size"),
        wall: (wall > 0.0).then_some(wall),
        corners: corners(case),
        part: 1.0,
    };
    pipe(shapes, &step)
}

fn sprung(shapes: &mut Shapes, case: &Case) -> Result<body::Body> {
    let spring = Spring {
        axis: Frame::WORLD,
        wire: case.number("wire"),
        diameter: case.number("diameter"),
        left: case.number("left") != 0.0,
    };
    let end = match case.word("end") {
        "open" => SpringEnd::Open,
        _ => SpringEnd::Closed { turns: case.number("dead"), gap: case.number("gap") },
    };
    compression(shapes, &spring, case.number("active"), case.number("length"), end, case.number("ground") != 0.0)
}

#[test]
fn cases() {
    judged::compare("sweep-faults", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let body = match case.word("op") {
            "pipe" => piped(&mut shapes, case)?,
            "sweep" => swept(&mut shapes, case)?,
            "spring" => sprung(&mut shapes, case)?,
            other => panic!("no operation {other}"),
        };
        ours::body(&shapes, &body)
    });
}
