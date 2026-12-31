// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lofted flanges against OpenCascade, OpenSCAD and the volume from the support functions of the outlines
//! (`cases/judged/sheet-metal-loft.txt`).

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use area2d::Border;
use body::Shapes;
use geom::{Curve, Frame, Segment};
use judged::Case;
use num::{Result, Vec3};
use sheet::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn line(a: (f64, f64), b: (f64, f64)) -> Segment {
    let (a, b) = (Vec3::new(a.0, a.1, 0.0), Vec3::new(b.0, b.1, 0.0));
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Segment {
    let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start, end }
}

/// An outline as `ops/sheet_metal_help_three` describes it.
fn outline(row: &[f64]) -> Border {
    let mut pieces = Vec::new();
    let mut add = |a: (f64, f64), b: (f64, f64)| {
        if (a.0 - b.0).hypot(a.1 - b.1) > 1e-9 {
            pieces.push(line(a, b));
        }
    };
    match row[0] as i32 {
        0 => return vec![(0, arc(row[1], row[2], row[3], -FRAC_PI_2, TAU - FRAC_PI_2))],
        1 => {
            let [a, b, rho, x, y] = [row[1], row[2], row[3], row[4], row[5]];
            let corners = [(a, -b), (a, b), (-a, b), (-a, -b)];
            if rho == 0.0 {
                add((x, y - b), (x + a, y - b));
                for i in 0..3 {
                    add((x + corners[i].0, y + corners[i].1), (x + corners[i + 1].0, y + corners[i + 1].1));
                }
                add((x - a, y - b), (x, y - b));
            } else {
                let (u, v) = (a - rho, b - rho);
                let turn = |i: usize, at: (f64, f64)| {
                    arc(x + at.0, y + at.1, rho, FRAC_PI_2 * (i as f64 - 1.0), FRAC_PI_2 * i as f64)
                };
                return [
                    line((x, y - b), (x + u, y - b)),
                    turn(0, (u, -v)),
                    line((x + a, y - v), (x + a, y + v)),
                    turn(1, (u, v)),
                    line((x + u, y + b), (x - u, y + b)),
                    turn(2, (-u, v)),
                    line((x - a, y + v), (x - a, y - v)),
                    turn(3, (-u, -v)),
                    line((x - u, y - b), (x, y - b)),
                ]
                .into_iter()
                .map(|piece| (0, piece))
                .collect();
            }
        }
        2 => {
            let points: Vec<(f64, f64)> = row[1..].chunks(2).map(|p| (p[0], p[1])).collect();
            for pair in points.windows(2) {
                add(pair[0], pair[1]);
            }
        }
        _ => {
            let [b, a, rho] = [row[1], row[2], row[3]];
            return [
                line((0.0, a), (0.0, rho)),
                arc(rho, rho, rho, PI, 1.5 * PI),
                line((rho, 0.0), (b - rho, 0.0)),
                arc(b - rho, rho, rho, 1.5 * PI, TAU),
                line((b, rho), (b, a)),
            ]
            .into_iter()
            .map(|piece| (0, piece))
            .collect();
        }
    }
    pieces.into_iter().map(|piece| (0, piece)).collect()
}

fn lofted(case: &Case) -> LoftedFlange {
    let vector = |name: &str| {
        let [x, y, z] = case.three(name);
        Vec3::new(x, y, z)
    };
    let [x, y] = [vector("x"), vector("y")];
    let facets = case.number("facets");
    LoftedFlange {
        place: Frame { origin: vector("origin"), x, y, z: x.cross(y) },
        style: if facets > 0.0 { LoftStyle::Facets(facets.to_radians()) } else { LoftStyle::Bent },
        outside: case.number("outside") != 0.0,
        gap: case.number("gap"),
        ..LoftedFlange::new(
            &Rule::new(case.number("t")),
            outline(&case.list("lower")),
            outline(&case.list("upper")),
            case.number("height"),
        )
    }
}

#[test]
fn lofts() {
    judged::compare("sheet-metal-loft", |case| -> Result<_> {
        let mut shapes = Shapes::default();
        let body = lofted(case).body(&mut shapes)?;
        ours::body(&shapes, &body)
    });
}
