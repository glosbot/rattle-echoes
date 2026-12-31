// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A ball between two groups of faces against OpenCascade, OpenSCAD and the formulas: the cases of
//! `kernel/cases/judged/roundings-rules_between.txt`, made by `kernel/cases/judges/ops/roundings-rules_between.py`.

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

use body::Shapes;
use feature::round_between;
use help::{Input, along_y, turned};
use judged::{Case, Ours, compare};
use num::Result;
use parts::{polygon, prism, rectangle};

type Spot = [f64; 3];

/// The input of a case, and a place on each face of the two groups.
struct Asked {
    input: Input,
    one: Vec<Spot>,
    other: Vec<Spot>,
}

fn asked(input: Input, one: &[Spot], other: &[Spot]) -> Asked {
    Asked { input, one: one.to_vec(), other: other.to_vec() }
}

/// The kinds that are a prism along y: its cross-section (x, z), and a place (x, z) on each of the two faces.
fn flat(case: &Case) -> Result<Asked> {
    let n = |name: &str| case.number(name);
    let l = n("l");
    let (corners, one, other) = match case.word("kind") {
        "bevel" => {
            let [w, h, a] = [n("w"), n("h"), n("a")];
            let (sin, cos) = n("t").to_radians().sin_cos();
            let foot = w - h * cos / sin;
            let lower = (w - a * cos, h - a * sin);
            let mut corners = vec![(0.0, 0.0), (foot, 0.0)];
            if a > 0.0 {
                corners.extend([lower, (w - a, h)]);
            } else {
                corners.push((w, h));
            }
            corners.push((0.0, h));
            let slant = ((foot + lower.0) / 2.0, lower.1 / 2.0);
            (corners, ((w - a) / 2.0, h), slant)
        }
        "step" => {
            let [w, h, a, b] = [n("w"), n("h"), n("a"), n("b")];
            let corners = vec![(0.0, 0.0), (w, 0.0), (w, h - b), (w - a, h - b), (w - a, h), (0.0, h)];
            (corners, ((w - a) / 2.0, h), (w, (h - b) / 2.0))
        }
        "inner" => {
            let [ww, th, hh, a] = [n("ww"), n("th"), n("hh"), n("a")];
            let corners = vec![(0.0, 0.0), (ww, 0.0), (ww, th), (th + a, th), (th, th + a), (th, hh), (0.0, hh)];
            (corners, ((ww + th + a) / 2.0, th), (th, (hh + th + a) / 2.0))
        }
        "relief" => {
            let [ww, th, hh, g] = [n("ww"), n("th"), n("hh"), n("g")];
            let corners = vec![
                (0.0, 0.0),
                (ww, 0.0),
                (ww, th),
                (th + g, th),
                (th + g, th - g),
                (th - g, th - g),
                (th - g, th + g),
                (th, th + g),
                (th, hh),
                (0.0, hh),
            ];
            (corners, ((ww + th + g) / 2.0, th), (th, (hh + th + g) / 2.0))
        }
        kind => panic!("a kind that this test does not know: {kind}"),
    };
    let input = Input::new(case, |shapes| Ok(along_y(shapes, &corners, 0.0, l)))?;
    let spot = |(x, z): (f64, f64)| [x, l / 2.0, z];
    Ok(asked(input, &[spot(one)], &[spot(other)]))
}

fn pin_rim(case: &Case) -> Result<Asked> {
    let [r, h, a] = ["radius", "h", "a"].map(|name| case.number(name));
    let input = Input::new(case, |shapes| turned(shapes, &[(0.0, 0.0), (r, 0.0), (r, h - a), (r - a, h), (0.0, h)]))?;
    // Away from the seams
    let (cos, sin) = (2f64.cos(), 2f64.sin());
    Ok(asked(input, &[[cos * r / 2.0, sin * r / 2.0, h]], &[[cos * r, sin * r, (h - a) / 2.0]]))
}

fn pin_foot(case: &Case) -> Result<Asked> {
    let [pw, th, r, h, a] = ["pw", "th", "radius", "h", "a"].map(|name| case.number(name));
    let input = Input::new(case, |shapes| {
        let plate = prism(shapes, &[rectangle(pw, pw)], 0.0, th);
        let pin = turned(shapes, &[(0.0, th), (r + a, th), (r, th + a), (r, th + h), (0.0, th + h)])?;
        body::join(shapes, &[&plate, &pin])
    })?;
    let (cos, sin) = (2f64.cos(), 2f64.sin());
    Ok(asked(input, &[[pw / 2.0 - 1.0, 1.0, th]], &[[cos * r, sin * r, th + (a + h) / 2.0]]))
}

/// The kinds `two` and `parallel`: a block.
fn block(case: &Case) -> Result<Asked> {
    let [w, d, h] = ["w", "d", "h"].map(|name| case.number(name));
    let corners = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
    let input = Input::new(case, |shapes| Ok(prism(shapes, &[polygon(&corners)], 0.0, h)))?;
    let top = [w / 2.0, d / 2.0, h];
    let other = match case.word("kind") {
        "two" => vec![[w / 2.0, 0.0, h / 2.0], [w, d / 2.0, h / 2.0]],
        _ => vec![[w / 2.0, d / 2.0, 0.0]],
    };
    Ok(asked(input, &[top], &other))
}

fn made(case: &Case) -> Result<Ours> {
    let asked = match case.word("kind") {
        "pin_rim" => pin_rim(case)?,
        "pin_foot" => pin_foot(case)?,
        "two" | "parallel" => block(case)?,
        _ => flat(case)?,
    };
    let faces = |spots: &[Spot]| -> Vec<u32> { spots.iter().map(|&[x, y, z]| asked.input.face(x, y, z)).collect() };
    let (one, other) = (faces(&asked.one), faces(&asked.other));
    let mut part = asked.input.part;
    let body = round_between(&mut part.shapes, &part.body, &part.topology, &one, &other, case.number("r"))?;
    let shapes: &Shapes = &part.shapes;
    ours::body(shapes, &body)
}

#[test]
fn between() {
    compare("roundings-rules_between", made);
}
