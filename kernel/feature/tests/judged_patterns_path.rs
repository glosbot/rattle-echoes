// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Patterns along a path against OpenCascade, OpenSCAD and formulas (`cases/judges/ops/patterns_path.py`): lines,
//! arcs, chains, ellipses, splines, paths in space and edges of a body, with copies that turn with the path or keep
//! their direction.

#[path = "patterns/build.rs"]
mod build;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, join, topology};
use feature::{Along, Distance, along, joined};
use geom::{Curve, Frame, Segment, Spline};
use judged::Case;
use num::{Error, Fault, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

fn three(row: &[f64], at: usize) -> Vec3 {
    Vec3::new(row[at], row[at + 1], row[at + 2])
}

/// One piece of a path; `cases/judges/ops/patterns_path.py` says what its numbers mean.
fn piece(row: &[f64]) -> Result<Segment> {
    let level = |origin: Vec3| Frame { origin, ..Frame::WORLD };
    let unit = |v: Vec3| v.unit().ok_or_else(|| Error::argument("a direction without a length"));
    Ok(match row[0] as u32 {
        0 => build::line(three(row, 1), three(row, 4)),
        2 => {
            let (z, x) = (unit(three(row, 4))?, unit(three(row, 7))?);
            let frame = Frame { origin: three(row, 1), x, y: z.cross(x), z };
            let curve = Curve::Circle { frame, radius: row[10] };
            Segment { curve, start: row[11].to_radians(), end: row[12].to_radians() }
        }
        3 => {
            let curve = Curve::Ellipse { frame: level(three(row, 1)), major: row[4], minor: row[5] };
            Segment { curve, start: row[6].to_radians(), end: row[7].to_radians() }
        }
        _ => {
            let n = row[1] as usize;
            let knots = row[2..n + 6].to_vec();
            let points = row[n + 6..].chunks(3).map(|p| three(p, 0)).collect();
            let (start, end) = (knots[0], knots[n + 3]);
            let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
            Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
        }
    })
}

/// The path of a case. Where the case has a `border`, the pieces name edges of the prism over it, and the path is made
/// of the curves that its topology gives for them.
fn path(shapes: &mut Shapes, c: &Case) -> Result<Vec<Segment>> {
    let wanted = c.rows("pieces").iter().map(|r| piece(r)).collect::<Result<Vec<_>>>()?;
    if !c.name.starts_with("edges_") {
        return Ok(wanted);
    }
    let border = c.rows("border").iter().map(|r| piece(r)).collect::<Result<Vec<_>>>()?;
    let prism = build::prism(shapes, &[build::border(border)], 0.0, c.number("thick"))?;
    let parts = topology(shapes, &prism)?;
    let middle = |s: &Segment| s.curve.point((s.start + s.end) / 2.0);
    wanted
        .iter()
        .map(|want| {
            let near = |e: &&body::Edge| (middle(&e.curve) - middle(want)).length() < 1e-6;
            let found = parts.edges.iter().find(near);
            found.map(|e| e.curve.clone()).ok_or_else(|| Error::broken("the prism has no such edge"))
        })
        .collect()
}

/// The original: an L of two boxes with a small box on top, moved to `at`.
fn made(shapes: &mut Shapes, c: &Case) -> Result<Body> {
    let at = c.three("at");
    let mut all = Vec::new();
    for p in c.rows("parts") {
        all.push(build::block(shapes, [p[3], p[4], p[5]], [p[0] + at[0], p[1] + at[1], p[2] + at[2]])?);
    }
    join(shapes, &all.iter().collect::<Vec<_>>())
}

#[test]
fn patterns_path() {
    judged::compare("patterns_path", |c| {
        let mut shapes = Shapes::default();
        let path = path(&mut shapes, c)?;
        let distance = match c.word("mode") {
            "step" => Distance::Step(c.number("value")),
            "total" => Distance::Total(c.number("value")),
            _ => Distance::Whole,
        };
        let pattern = Along {
            path: &path,
            count: c.number("count") as u32,
            distance,
            start: c.number("start"),
            symmetric: c.number("symmetric") != 0.0,
            turns: c.number("turns") != 0.0,
        };
        let places = along(&pattern)?;
        let original = made(&mut shapes, c)?;
        let body = joined(&mut shapes, &[&original], &places)?;
        ours::body(&shapes, &body)
    });
}

fn refused<T: std::fmt::Debug>(result: Result<T>, fault: Fault, word: &str) {
    let error = result.expect_err(word);
    assert_eq!(error.fault, fault, "{error}");
    assert!(error.text.contains(word), "{error} does not say {word}");
}

#[test]
fn paths_refuse_wrong_input() {
    let v = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let line = [build::line(v(0.0, 0.0), v(10.0, 0.0))];
    let ring = [build::arc(Vec3::ZERO, 5.0, 0.0, TAU)];
    let whole =
        |path, count| Along { path, count, distance: Distance::Whole, start: 0.0, symmetric: false, turns: true };
    let by = |path, count, distance| along(&Along { distance, ..whole(path, count) });
    refused(by(&line, 3, Distance::Step(6.0)), Fault::Refused, "long");
    refused(by(&line, 3, Distance::Step(-1.0)), Fault::Refused, "long");
    refused(by(&line, 3, Distance::Total(11.0)), Fault::Refused, "long");
    refused(by(&ring, 3, Distance::Step(20.0)), Fault::Refused, "more than once");
    refused(by(&line, 3, Distance::Step(0.0)), Fault::Refused, "same place");
    refused(by(&line, 3, Distance::Total(0.0)), Fault::Refused, "same place");
    refused(by(&line, 0, Distance::Step(1.0)), Fault::Argument, "original");
    refused(by(&line, 3, Distance::Step(f64::NAN)), Fault::Argument, "distance");
    refused(by(&line, 3, Distance::Total(f64::INFINITY)), Fault::Argument, "distance");
    refused(along(&Along { symmetric: true, ..whole(&line, 3) }), Fault::Refused, "middle");
    refused(along(&Along { start: 11.0, ..whole(&line, 2) }), Fault::Refused, "stand");
    refused(along(&Along { start: -1.0, ..whole(&line, 2) }), Fault::Refused, "stand");
    refused(along(&whole(&[], 3)), Fault::Refused, "length");
    let gap = [line[0].clone(), build::line(v(10.0, 1.0), v(20.0, 1.0))];
    refused(along(&whole(&gap, 3)), Fault::Refused, "gap");
    let back = [line[0].clone(), build::line(v(10.0, 0.0), v(4.0, 0.0))];
    refused(along(&whole(&back, 3)), Fault::Refused, "back the way");
    let odd = [Segment { end: f64::NAN, ..line[0].clone() }];
    refused(along(&whole(&odd, 3)), Fault::Argument, "no length");
}
