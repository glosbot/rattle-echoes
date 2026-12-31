// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rounding the edges that a rule chooses against OpenCascade, OpenSCAD and the formulas: the cases of
//! `kernel/cases/judged/roundings-rules_edges.txt`, made by `kernel/cases/judges/ops/roundings-rules_edges.py`.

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

use body::{Shapes, cut, join};
use feature::{Radius, Rounding, Rule, edges_by_rule, fillet};
use help::{Input, along_y, pin};
use judged::{Case, Ours, compare};
use num::Result;
use parts::{polygon, prism, rectangle, v};

fn flat(rows: &[Vec<f64>]) -> Vec<(f64, f64)> {
    let numbers = rows.concat();
    numbers.chunks(2).map(|p| (p[0], p[1])).collect()
}

fn input(case: &Case) -> Result<Input> {
    let n = |name: &str| case.number(name);
    match case.word("kind") {
        "block" => {
            let [w, d, h] = [n("w"), n("d"), n("h")];
            let corners = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
            Input::new(case, |shapes| Ok(prism(shapes, &[polygon(&corners)], 0.0, h)))
        }
        "lplate" => {
            let (h, radius, x, y) = (n("h"), n("hole"), n("hx"), n("hy"));
            let corners = flat(&case.rows("outline"));
            Input::new(case, |shapes| {
                let plate = prism(shapes, &[polygon(&corners)], 0.0, h);
                let tool = pin(shapes, v(x, y, -1.0), v(x, y, h + 1.0), radius)?;
                cut(shapes, &plate, &[&tool])
            })
        }
        "step" => {
            let corners = flat(&case.rows("outline"));
            let d = n("d");
            Input::new(case, |shapes| Ok(along_y(shapes, &corners, 0.0, d)))
        }
        "pinplate" => {
            let [pw, th, radius, h] = [n("pw"), n("th"), n("radius"), n("h")];
            Input::new(case, |shapes| {
                let plate = prism(shapes, &[rectangle(pw, pw)], 0.0, th);
                let pin = pin(shapes, v(0.0, 0.0, th), v(0.0, 0.0, th + h), radius)?;
                join(shapes, &[&plate, &pin])
            })
        }
        "pocket" => {
            let [w, d, h, pw, pd, depth] = [n("w"), n("d"), n("h"), n("pw"), n("pd"), n("depth")];
            let (x, y) = ((w - pw) / 2.0, (d - pd) / 2.0);
            let outer = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
            let inner = [(x, y), (x + pw, y), (x + pw, y + pd), (x, y + pd)];
            Input::new(case, |shapes| {
                let block = prism(shapes, &[polygon(&outer)], 0.0, h);
                let tool = prism(shapes, &[polygon(&inner)], h - depth, h + 1.0);
                cut(shapes, &block, &[&tool])
            })
        }
        kind => panic!("a kind that this test does not know: {kind}"),
    }
}

fn made(case: &Case) -> Result<Ours> {
    let input = input(case)?;
    let (top, front, right, left);
    let rule = match case.word("rule") {
        "outer" => Rule::Outer,
        "inner" => Rule::Inner,
        "face" => {
            assert_eq!(case.word("face"), "top");
            // A corner of the plate, away from the hole
            top = [input.face(1.0, 1.0, case.number("h"))];
            Rule::Face(top[0])
        }
        "between" => {
            let [w, d, h] = ["w", "d", "h"].map(|name| case.number(name));
            let y0 = input.face(w / 2.0, 0.0, h / 2.0);
            let y1 = input.face(w / 2.0, d, h / 2.0);
            match case.word("pair") {
                "top_front_back" => {
                    top = [input.face(w / 2.0, d / 2.0, h)];
                    front = [y0, y1];
                    Rule::Between(&top, &front)
                }
                "uprights" => {
                    right = [y0, input.face(w, d / 2.0, h / 2.0)];
                    left = [y1, input.face(0.0, d / 2.0, h / 2.0)];
                    Rule::Between(&right, &left)
                }
                pair => panic!("a pair that this test does not know: {pair}"),
            }
        }
        rule => panic!("a rule that this test does not know: {rule}"),
    };
    let mut part = input.part;
    let edges = edges_by_rule(&part.shapes, &part.topology, &rule)?;
    let rounding = Rounding { edges, radius: Radius::Constant(case.number("r")), smooth: false };
    let body = fillet(&mut part.shapes, &part.body, &part.topology, &[rounding], true)?;
    let shapes: &Shapes = &part.shapes;
    ours::body(shapes, &body)
}

#[test]
fn edges() {
    compare("roundings-rules_edges", made);
}
