// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The full round against OpenCascade, OpenSCAD and the formulas: the cases of
//! `kernel/cases/judged/roundings-rules_full.txt`, made by `kernel/cases/judges/ops/roundings-rules_full.py`.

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

use body::{Body, Shapes, cut};
use feature::{cuboid, full_round};
use help::{Input, along_y, pin, raised, turned};
use judged::{Case, Ours, compare};
use num::Result;
use parts::{arc, line, polygon, prism, v};
use std::f64::consts::{FRAC_PI_2 as QUARTER, PI};

type Spot = [f64; 3];

/// The input of a case, and a place on each face of the three groups.
struct Asked {
    input: Input,
    side: Vec<Spot>,
    middle: Vec<Spot>,
    other: Vec<Spot>,
}

fn asked(input: Input, side: &[Spot], middle: &[Spot], other: &[Spot]) -> Asked {
    Asked { input, side: side.to_vec(), middle: middle.to_vec(), other: other.to_vec() }
}

fn cot(degrees: f64) -> f64 {
    1.0 / degrees.to_radians().tan()
}

/// The corners (x, z) of the cross-section of a bar, a ring wall moved by `from`.
fn section(case: &Case, from: f64) -> [(f64, f64); 4] {
    let [w, h] = [case.number("w"), case.number("h")];
    let (a, b) = (h * cot(case.number("t1")), h * cot(case.number("t2")));
    [(from + a, 0.0), (from + w - b, 0.0), (from + w, h), (from, h)]
}

/// The kinds `bar`, `ends`, `hole_bar`, `shallow` and `same`.
fn bar(case: &Case) -> Result<Asked> {
    let [w, l] = ["w", "l"].map(|name| case.number(name));
    let corners = section(case, 0.0);
    let kind = case.word("kind");
    let input = Input::new(case, |shapes| match kind {
        "ends" => {
            let [front, back] = [case.two("front"), case.two("back")];
            let mut body = along_y(shapes, &corners, -30.0, l + 30.0);
            for ([a, b], y, out) in [(front, 0.0, -1.0), (back, l, 1.0)] {
                let normal = v(-a, 1.0, -b) * (1.0 / v(-a, 1.0, -b).length());
                let across = normal.cross(v(1.0, 0.0, 0.0)) * (1.0 / normal.cross(v(1.0, 0.0, 0.0)).length());
                let size = v(200.0, 200.0, 100.0);
                let centre = v(0.0, y, 0.0) + normal * (out * size.z / 2.0);
                let frame = geom::Frame { origin: centre, x: across.cross(normal), y: across, z: normal };
                let tool = cuboid(shapes, &frame, size)?;
                body = cut(shapes, &body, &[&tool])?;
            }
            Ok(body)
        }
        "hole_bar" => {
            let body = along_y(shapes, &corners, 0.0, l);
            let [radius, z] = [case.number("hole"), case.number("zc")];
            let tool = pin(shapes, v(-1.0, l / 2.0, z), v(w + 1.0, l / 2.0, z), radius)?;
            cut(shapes, &body, &[&tool])
        }
        _ => Ok(along_y(shapes, &corners, 0.0, l)),
    })?;
    let middle_of =
        |i: usize, j: usize| [(corners[i].0 + corners[j].0) / 2.0, l / 2.0, (corners[i].1 + corners[j].1) / 2.0];
    // Off the hole in the middle of the bar
    let off = |mut p: Spot| {
        p[1] = l / 8.0;
        p
    };
    let (side, top, other) = (off(middle_of(3, 0)), off(middle_of(2, 3)), off(middle_of(1, 2)));
    let other = if kind == "same" { side } else { other };
    Ok(asked(input, &[side], &[top], &[other]))
}

fn taper(case: &Case) -> Result<Asked> {
    let [w0, w1, h, l] = ["w0", "w1", "h", "l"].map(|name| case.number(name));
    let flat = [(-w0 / 2.0, 0.0), (w0 / 2.0, 0.0), (w1 / 2.0, l), (-w1 / 2.0, l)];
    let input = Input::new(case, |shapes| Ok(prism(shapes, &[polygon(&flat)], 0.0, h)))?;
    let x = (w0 + w1) / 4.0;
    Ok(asked(input, &[[-x, l / 2.0, h / 2.0]], &[[0.0, l / 2.0, h]], &[[x, l / 2.0, h / 2.0]]))
}

fn ring(case: &Case) -> Result<Asked> {
    let corners = section(case, case.number("ri"));
    let input = Input::new(case, |shapes| turned(shapes, &corners))?;
    // Away from the seams
    let spot = |i: usize, j: usize| {
        let (radius, z) = ((corners[i].0 + corners[j].0) / 2.0, (corners[i].1 + corners[j].1) / 2.0);
        [radius * 2f64.cos(), radius * 2f64.sin(), z]
    };
    Ok(asked(input, &[spot(3, 0)], &[spot(2, 3)], &[spot(1, 2)]))
}

/// The kinds `cup` and `open`.
fn wall(case: &Case) -> Result<Asked> {
    let [len, outer, t, h] = ["len", "radius", "t", "h"].map(|name| case.number(name));
    let inner = outer - t;
    let floor = if case.word("kind") == "cup" { case.number("f") } else { 0.0 };
    let straight = |x0, y0, x1, y1| line(v(x0, y0, 0.0), v(x1, y1, 0.0));
    let track = |radius: f64| {
        vec![
            straight(0.0, -radius, len, -radius),
            arc(len, 0.0, radius, -QUARTER, QUARTER),
            straight(len, radius, 0.0, radius),
            arc(0.0, 0.0, radius, QUARTER, QUARTER + PI),
        ]
    };
    let input = Input::new(case, |shapes| {
        if floor > 0.0 {
            let body = raised(shapes, track(outer), 0.0, h);
            let tool = raised(shapes, track(inner), floor, h + 1.0);
            return cut(shapes, &body, &[&tool]);
        }
        let around = vec![
            straight(0.0, -outer, len, -outer),
            arc(len, 0.0, outer, -QUARTER, QUARTER),
            straight(len, outer, 0.0, outer),
            straight(0.0, outer, 0.0, inner),
            straight(0.0, inner, len, inner),
            arc(len, 0.0, inner, -QUARTER, QUARTER).reversed(),
            straight(len, -inner, 0.0, -inner),
            straight(0.0, -inner, 0.0, -outer),
        ];
        Ok(raised(shapes, around, 0.0, h))
    })?;
    let spots = |radius: f64, z: f64| {
        let mut spots = vec![[len / 2.0, -radius, z], [len / 2.0, radius, z], [len + radius, 0.0, z]];
        if floor > 0.0 {
            spots.push([-radius, 0.0, z]);
        }
        spots
    };
    let top = [len / 2.0, -(inner + t / 2.0), h];
    Ok(asked(input, &spots(inner, (floor + h) / 2.0), &[top], &spots(outer, h / 2.0)))
}

fn groove(case: &Case) -> Result<Asked> {
    let [bw, height, l, x0, gw, g] = ["bw", "height", "l", "x0", "gw", "g"].map(|name| case.number(name));
    let (x1, floor) = (x0 + gw, height - g);
    let corners =
        [(0.0, 0.0), (bw, 0.0), (bw, height), (x1, height), (x1, floor), (x0, floor), (x0, height), (0.0, height)];
    let input = Input::new(case, |shapes| Ok(along_y(shapes, &corners, 0.0, l)))?;
    let (y, z) = (l / 2.0, height - g / 2.0);
    Ok(asked(input, &[[x0, y, z]], &[[x0 + gw / 2.0, y, floor]], &[[x1, y, z]]))
}

fn lever(case: &Case) -> Result<Asked> {
    let [len, w, t, hx, radius] = ["len", "w", "t", "hx", "hole"].map(|name| case.number(name));
    let flat = [(0.0, -w / 2.0), (len, -w / 2.0), (len, w / 2.0), (0.0, w / 2.0)];
    let input = Input::new(case, |shapes| {
        let body = prism(shapes, &[polygon(&flat)], 0.0, t);
        let tool = pin(shapes, v(hx, 0.0, -1.0), v(hx, 0.0, t + 1.0), radius)?;
        cut(shapes, &body, &[&tool])
    })?;
    let side = |y: f64| [len / 2.0, y, t / 2.0];
    Ok(asked(input, &[side(-w / 2.0)], &[[len, 0.0, t / 2.0]], &[side(w / 2.0)]))
}

fn made(case: &Case) -> Result<Ours> {
    let asked = match case.word("kind") {
        "bar" | "ends" | "hole_bar" | "shallow" | "same" => bar(case)?,
        "taper" => taper(case)?,
        "ring" => ring(case)?,
        "cup" | "open" => wall(case)?,
        "groove" => groove(case)?,
        "lever" => lever(case)?,
        kind => panic!("a kind that this test does not know: {kind}"),
    };
    let faces = |spots: &[Spot]| -> Vec<u32> { spots.iter().map(|&[x, y, z]| asked.input.face(x, y, z)).collect() };
    let (side, middle, other) = (faces(&asked.side), faces(&asked.middle), faces(&asked.other));
    let mut part = asked.input.part;
    let body: Body = full_round(&mut part.shapes, &part.body, &part.topology, &side, &middle, &other)?;
    let shapes: &Shapes = &part.shapes;
    ours::body(shapes, &body)
}

#[test]
fn full() {
    compare("roundings-rules_full", made);
}
