// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The flat patterns of lofted flanges, as plates, against OpenCascade and OpenSCAD, which unroll them themselves
//! (`cases/judged/sheet-metal-loft-flat.txt`).

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use area2d::Border;
use body::Shapes;
use feature::{Extrude, extrude};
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

fn border(pieces: impl IntoIterator<Item = Segment>) -> Border {
    pieces.into_iter().map(|piece| (0, piece)).collect()
}

/// An outline as `ops/sheet_metal_help_three` describes it.
fn outline(row: &[f64]) -> Border {
    match row[0] as i32 {
        0 => border([arc(row[1], row[2], row[3], -FRAC_PI_2, TAU - FRAC_PI_2)]),
        1 => {
            let [a, b, rho, x, y] = [row[1], row[2], row[3], row[4], row[5]];
            let (u, v) = (a - rho, b - rho);
            let turn = |i: f64, p: f64, q: f64| {
                (rho > 0.0).then(|| arc(x + p, y + q, rho, FRAC_PI_2 * (i - 1.0), FRAC_PI_2 * i))
            };
            let side = |p: (f64, f64), q: (f64, f64)| Some(line((x + p.0, y + p.1), (x + q.0, y + q.1)));
            let pieces = [
                side((0.0, -b), (u, -b)),
                turn(0.0, u, -v),
                side((a, -v), (a, v)),
                turn(1.0, u, v),
                side((u, b), (-u, b)),
                turn(2.0, -u, v),
                side((-a, v), (-a, -v)),
                turn(3.0, -u, -v),
                side((-u, -b), (0.0, -b)),
            ];
            border(pieces.into_iter().flatten())
        }
        2 => {
            let points: Vec<(f64, f64)> = row[1..].chunks(2).map(|p| (p[0], p[1])).collect();
            border(points.windows(2).map(|pair| line(pair[0], pair[1])))
        }
        _ => {
            let [b, a, rho] = [row[1], row[2], row[3]];
            border([
                line((0.0, a), (0.0, rho)),
                arc(rho, rho, rho, PI, 1.5 * PI),
                line((rho, 0.0), (b - rho, 0.0)),
                arc(b - rho, rho, rho, 1.5 * PI, TAU),
                line((b, rho), (b, a)),
            ])
        }
    }
}

fn lofted(case: &Case) -> LoftedFlange {
    let facets = case.number("facets");
    LoftedFlange {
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
fn flat_patterns() {
    judged::compare("sheet-metal-loft-flat", |case| -> Result<_> {
        let mut shapes = Shapes::default();
        let pattern = lofted(case).flat_pattern()?;
        let plate = Extrude {
            place: Frame::WORLD,
            borders: &pattern.outline,
            start: 0.0,
            end: case.number("t"),
            taper: [0.0, 0.0],
            solid: true,
        };
        let body = extrude(&mut shapes, &plate)?;
        ours::body(&shapes, &body)
    });
}
