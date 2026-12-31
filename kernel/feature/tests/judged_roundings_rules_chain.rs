// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rounding only the named edges of a tangent chain against OpenCascade, OpenSCAD and the formulas: the cases of
//! `kernel/cases/judged/roundings-rules_chain.txt`, made by `kernel/cases/judges/ops/roundings-rules_chain.py`.

#[path = "round/judged_help.rs"]
#[allow(dead_code)]
mod help;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[path = "edges/parts.rs"]
#[allow(dead_code)]
mod parts;

use body::{Shapes, cut};
use feature::{Extrude, Radius, Rounding, extrude, fillet};
use geom::{Frame, Segment};
use help::Input;
use judged::{Case, Ours, compare};
use num::Result;
use parts::{arc, line, outline, polygon, prism, v};
use std::f64::consts::{FRAC_PI_2, PI};

/// A piece of the path in (x, y).
enum Piece {
    Line([f64; 2], [f64; 2]),
    /// Centre, radius, first angle and turn.
    Arc([f64; 2], f64, f64, f64),
}

impl Piece {
    fn segment(&self) -> Segment {
        match *self {
            Piece::Line(a, b) => line(v(a[0], a[1], 0.0), v(b[0], b[1], 0.0)),
            Piece::Arc([x, y], radius, from, turn) => arc(x, y, radius, from, from + turn),
        }
    }

    fn middle(&self, z: f64) -> [f64; 3] {
        match *self {
            Piece::Line(a, b) => [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, z],
            Piece::Arc([x, y], radius, from, turn) => {
                let (sin, cos) = (from + turn / 2.0).sin_cos();
                [x + radius * cos, y + radius * sin, z]
            }
        }
    }
}

/// A rectangle with rounded corners, from the line y = y0 counter-clockwise.
fn round_rectangle(x0: f64, y0: f64, a: f64, b: f64, c: f64) -> Vec<Piece> {
    let (x1, y1, q) = (x0 + a, y0 + b, FRAC_PI_2);
    vec![
        Piece::Line([x0 + c, y0], [x1 - c, y0]),
        Piece::Arc([x1 - c, y0 + c], c, -q, q),
        Piece::Line([x1, y0 + c], [x1, y1 - c]),
        Piece::Arc([x1 - c, y1 - c], c, 0.0, q),
        Piece::Line([x1 - c, y1], [x0 + c, y1]),
        Piece::Arc([x0 + c, y1 - c], c, q, q),
        Piece::Line([x0, y1 - c], [x0, y0 + c]),
        Piece::Arc([x0 + c, y0 + c], c, PI, q),
    ]
}

fn race_track(len: f64, radius: f64) -> Vec<Piece> {
    vec![
        Piece::Line([0.0, -radius], [len, -radius]),
        Piece::Arc([len, 0.0], radius, -FRAC_PI_2, PI),
        Piece::Line([len, radius], [0.0, radius]),
        Piece::Arc([0.0, 0.0], radius, FRAC_PI_2, PI),
    ]
}

fn segments(path: &[Piece]) -> Vec<Segment> {
    path.iter().map(Piece::segment).collect()
}

/// The body of a case, its path and the height of the path.
fn asked(case: &Case) -> Result<(Input, Vec<Piece>, f64)> {
    let n = |name: &str| case.number(name);
    let h = n("h");
    Ok(match case.word("kind") {
        "plate" => {
            let path = round_rectangle(0.0, 0.0, n("a"), n("b"), n("c"));
            let top = segments(&path);
            let input = Input::new(case, |shapes| Ok(prism(shapes, &[outline(top)], 0.0, h)))?;
            (input, path, h)
        }
        "pocket" => {
            let [a, b, depth] = [n("a"), n("b"), n("depth")];
            let path = round_rectangle(n("x0"), n("y0"), n("pw"), n("pd"), n("c"));
            let floor = segments(&path);
            let corners = [(0.0, 0.0), (a, 0.0), (a, b), (0.0, b)];
            let input = Input::new(case, |shapes| {
                let block = prism(shapes, &[polygon(&corners)], 0.0, h);
                let tool = prism(shapes, &[outline(floor)], h - depth, h + 1.0);
                cut(shapes, &block, &[&tool])
            })?;
            (input, path, h - depth)
        }
        "track" => {
            let [len, radius, t] = [n("len"), n("radius"), n("t")];
            let path = race_track(len, radius);
            let top = segments(&path);
            // The outline lies in the plane of the top; downwards the sides lean inwards
            let lean = (90.0 - t).to_radians();
            let input = Input::new(case, |shapes| {
                let border = outline(top);
                let place = Frame { origin: v(0.0, 0.0, h), ..Frame::WORLD };
                let taper = [-lean, 0.0];
                extrude(shapes, &Extrude { place, borders: &[border], start: -h, end: 0.0, taper, solid: true })
            })?;
            (input, path, h)
        }
        kind => panic!("a kind that this test does not know: {kind}"),
    })
}

fn made(case: &Case) -> Result<Ours> {
    let (input, path, z) = asked(case)?;
    let named = case.list("named");
    let edges = named.iter().map(|&i| {
        let [x, y, z] = path[i as usize].middle(z);
        input.edge(x, y, z)
    });
    let rounding = Rounding { edges: edges.collect(), radius: Radius::Constant(case.number("r")), smooth: false };
    let mut part = input.part;
    // Only the named edges, without `tangent_chain`
    let body = fillet(&mut part.shapes, &part.body, &part.topology, &[rounding], true)?;
    let shapes: &Shapes = &part.shapes;
    ours::body(shapes, &body)
}

#[test]
fn chain() {
    compare("roundings-rules_chain", made);
}
