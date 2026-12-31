// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whole bodies with round outer edges against OpenCascade, OpenSCAD and the formulas: the cases of
//! `kernel/cases/judged/roundings-rules_all.txt`, made by `kernel/cases/judges/ops/roundings-rules_all.py`.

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

use body::{Body, Shapes, cut, join};
use feature::{End, cone, cuboid, pyramid, round_all, sew};
use geom::Frame;
use help::{Input, along_y, exact_box, pin, spun, upright};
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use parts::{arc, circle, half, line, outline, placed, polygon, prism, rectangle, v};
use std::f64::consts::FRAC_PI_2;

fn flat(rows: &[Vec<f64>]) -> Vec<(f64, f64)> {
    let numbers = rows.concat();
    numbers.chunks(2).map(|p| (p[0], p[1])).collect()
}

/// A body with these flat faces, each walked counter-clockwise as seen from outside.
fn polytope(shapes: &mut Shapes, points: &[Vec3], faces: &[[usize; 3]]) -> Result<Body> {
    let faces: Vec<_> = faces.iter().map(|face| vec![face.iter().map(|&i| points[i]).collect()]).collect();
    sew(shapes, &faces)
}

fn tetrahedron(shapes: &mut Shapes, e: f64) -> Result<Body> {
    let (high, deep) = (e * 3f64.sqrt() / 2.0, e * 3f64.sqrt() / 6.0);
    let tip = v(e / 2.0, deep, e * (2.0 / 3.0f64).sqrt());
    let points = [v(0.0, 0.0, 0.0), v(e, 0.0, 0.0), v(e / 2.0, high, 0.0), tip];
    polytope(shapes, &points, &[[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]])
}

fn octahedron(shapes: &mut Shapes, a: f64) -> Result<Body> {
    let points = [v(a, 0.0, 0.0), v(-a, 0.0, 0.0), v(0.0, a, 0.0), v(0.0, -a, 0.0), v(0.0, 0.0, a), v(0.0, 0.0, -a)];
    let mut faces = Vec::new();
    for x in [0, 1] {
        for y in [2, 3] {
            for z in [4, 5] {
                let odd = (usize::from(x == 1) + usize::from(y == 3) + usize::from(z == 5)) % 2 == 1;
                faces.push(if odd { [x, z, y] } else { [x, y, z] });
            }
        }
    }
    polytope(shapes, &points, &faces)
}

/// A line from (0, 0), a quarter circle of this radius, and the line back.
fn quarter(radius: f64) -> sketch::Border {
    let at = |x, y| v(x, y, 0.0);
    outline(vec![
        line(at(0.0, 0.0), at(radius, 0.0)),
        arc(0.0, 0.0, radius, 0.0, FRAC_PI_2),
        line(at(0.0, radius), at(0.0, 0.0)),
    ])
}

fn input(case: &Case) -> Result<Input> {
    let n = |name: &str| case.number(name);
    let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
    match case.word("kind") {
        "block" => {
            let [w, d, h] = [n("w"), n("d"), n("h")];
            let corners = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
            Input::new(case, |shapes| Ok(prism(shapes, &[polygon(&corners)], 0.0, h)))
        }
        "prism" | "lprism" => {
            let corners = flat(&case.rows("outline"));
            let l = n("l");
            Input::new(case, |shapes| Ok(along_y(shapes, &corners, 0.0, l)))
        }
        "tetrahedron" => Input::new(case, |shapes| tetrahedron(shapes, n("edge"))),
        "octahedron" => Input::new(case, |shapes| octahedron(shapes, n("a"))),
        "pyramid" => {
            let (sides, radius, h) = (n("sides") as u32, n("radius"), n("h"));
            Input::new(case, |shapes| pyramid(shapes, &Frame::WORLD, sides, [radius, 0.0], h))
        }
        "cylinder" => {
            let (radius, h) = (n("radius"), n("h"));
            Input::new(case, |shapes| Ok(prism(shapes, &[circle(0.0, 0.0, radius)], 0.0, h)))
        }
        "cone" => {
            let (radius, h) = (n("radius"), n("h"));
            Input::new(case, |shapes| cone(shapes, end(0.0, radius), end(h, 0.0)))
        }
        "frustum" => {
            let (radius, top, h) = (n("radius"), n("top"), n("h"));
            Input::new(case, |shapes| cone(shapes, end(0.0, radius), end(h, top)))
        }
        "halfball" => {
            let radius = n("radius");
            Input::new(case, |shapes| spun(shapes, quarter(radius)))
        }
        "half" | "quarter" => {
            let (radius, l) = (n("radius"), n("l"));
            let side = if case.word("kind") == "half" { half(radius) } else { quarter(radius) };
            Input::new(case, |shapes| Ok(placed(shapes, upright(), &[side], -l, 0.0)))
        }
        "slanted" => {
            let (radius, h, slope) = (n("radius"), n("h"), n("slope"));
            Input::new(case, |shapes| {
                let long = prism(shapes, &[circle(0.0, 0.0, radius)], 0.0, h + slope.abs() * radius + 5.0);
                // A block whose lower face is the slanted plane
                let normal = v(-slope, 0.0, 1.0) * (1.0 / v(-slope, 0.0, 1.0).length());
                let size = v(8.0 * radius, 8.0 * radius, 4.0 * radius);
                let centre = v(0.0, 0.0, h) + normal * (size.z / 2.0);
                let frame = Frame { origin: centre, x: Vec3::Y.cross(normal), y: Vec3::Y, z: normal };
                let tool = cuboid(shapes, &frame, size)?;
                cut(shapes, &long, &[&tool])
            })
        }
        "pinplate" => {
            let [pw, th, radius, h] = [n("pw"), n("th"), n("radius"), n("h")];
            Input::new(case, |shapes| {
                let plate = prism(shapes, &[rectangle(pw, pw)], 0.0, th);
                let pin = pin(shapes, v(0.0, 0.0, th), v(0.0, 0.0, th + h), radius)?;
                join(shapes, &[&plate, &pin])
            })
        }
        "holeblock" => {
            let [w, d, h, radius, x, y] = [n("w"), n("d"), n("h"), n("hole"), n("hx"), n("hy")];
            let corners = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
            Input::new(case, |shapes| {
                let block = prism(shapes, &[polygon(&corners)], 0.0, h);
                let tool = pin(shapes, v(x, y, -1.0), v(x, y, h + 1.0), radius)?;
                cut(shapes, &block, &[&tool])
            })
        }
        kind => panic!("a kind that this test does not know: {kind}"),
    }
}

fn made(case: &Case) -> Result<Ours> {
    let mut part = input(case)?.part;
    let body = round_all(&mut part.shapes, &part.body, &part.topology, case.number("r"))?;
    let shapes: &Shapes = &part.shapes;
    // The box of the exact faces, see `exact_box`: the box of the mesh is short by up to the 0.002 mm of the facets
    exact_box(shapes, &body, ours::body(shapes, &body)?)
}

#[test]
fn all() {
    compare("roundings-rules_all", made);
}
