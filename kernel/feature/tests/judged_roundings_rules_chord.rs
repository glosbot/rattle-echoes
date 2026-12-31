// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings given by their chord against OpenCascade, OpenSCAD and the formulas: the cases of
//! `kernel/cases/judged/roundings-rules_chord.txt`, made by `kernel/cases/judges/ops/roundings-rules_chord.py`.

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
use feature::{Radius, Rounding, cuboid, fillet};
use geom::Frame;
use help::{Input, along_y, exact_box, turned};
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use parts::{circle, polygon, prism, rectangle, v};

type Spot = [f64; 3];

fn flat(rows: &[Vec<f64>]) -> Vec<(f64, f64)> {
    let numbers = rows.concat();
    numbers.chunks(2).map(|p| (p[0], p[1])).collect()
}

/// A place on a circle around the z axis, away from the seams.
fn on_circle(radius: f64, z: f64) -> Spot {
    [radius * 2f64.cos(), radius * 2f64.sin(), z]
}

/// The body of a case and a place on each of its edges.
fn asked(case: &Case) -> Result<(Input, Vec<Spot>)> {
    let n = |name: &str| case.number(name);
    Ok(match case.word("kind") {
        "wedge" => {
            let [w, h, l] = [n("w"), n("h"), n("l")];
            let (sin, cos) = n("t").to_radians().sin_cos();
            let corners = [(0.0, 0.0), (w - h * cos / sin, 0.0), (w, h), (0.0, h)];
            let input = Input::new(case, |shapes| Ok(along_y(shapes, &corners, 0.0, l)))?;
            (input, vec![[w, l / 2.0, h]])
        }
        "several" => {
            let outline = flat(&case.rows("outline"));
            let high = n("height");
            let input = Input::new(case, |shapes| Ok(prism(shapes, &[polygon(&outline)], 0.0, high)))?;
            let corners = case.list("corners");
            let spot = |&i: &f64| {
                let (x, y) = outline[i as usize];
                [x, y, high / 2.0]
            };
            (input, corners.iter().map(spot).collect())
        }
        "inner" => {
            let outline = flat(&case.rows("outline"));
            let l = n("l");
            let input = Input::new(case, |shapes| Ok(along_y(shapes, &outline, 0.0, l)))?;
            let (x, z) = outline[n("corner") as usize];
            (input, vec![[x, l / 2.0, z]])
        }
        "rim" => {
            let [radius, h] = [n("radius"), n("h")];
            let input = Input::new(case, |shapes| Ok(prism(shapes, &[circle(0.0, 0.0, radius)], 0.0, h)))?;
            (input, vec![on_circle(radius, h)])
        }
        "cone_rim" => {
            let [radius, top, h] = [n("radius"), n("top"), n("h")];
            let corners = [(0.0, 0.0), (radius, 0.0), (top, h), (0.0, h)];
            let input = Input::new(case, |shapes| turned(shapes, &corners))?;
            (input, vec![on_circle(top, h)])
        }
        "foot" => {
            let [pw, th, radius, top, h] = [n("pw"), n("th"), n("radius"), n("top"), n("h")];
            let input = Input::new(case, |shapes| {
                let plate = prism(shapes, &[rectangle(pw, pw)], 0.0, th);
                let pin = turned(shapes, &[(0.0, th), (radius, th), (top, th + h), (0.0, th + h)])?;
                join(shapes, &[&plate, &pin])
            })?;
            (input, vec![on_circle(radius, th)])
        }
        "slanted" => {
            let [radius, h, slope] = [n("radius"), n("h"), n("slope")];
            let input = Input::new(case, |shapes| {
                let long = prism(shapes, &[circle(0.0, 0.0, radius)], 0.0, h + slope.abs() * radius + 5.0);
                // A block whose lower face is the slanted plane
                let normal = v(-slope, 0.0, 1.0) * (1.0 / v(-slope, 0.0, 1.0).length());
                let size = v(8.0 * radius, 8.0 * radius, 4.0 * radius);
                let centre = v(0.0, 0.0, h) + normal * (size.z / 2.0);
                let frame = Frame { origin: centre, x: Vec3::Y.cross(normal), y: Vec3::Y, z: normal };
                let tool = cuboid(shapes, &frame, size)?;
                cut(shapes, &long, &[&tool])
            })?;
            let [x, y, _] = on_circle(radius, 0.0);
            (input, vec![[x, y, h + slope * x]])
        }
        kind => panic!("a kind that this test does not know: {kind}"),
    })
}

fn made(case: &Case) -> Result<Ours> {
    let (input, spots) = asked(case)?;
    let mut edges: Vec<u32> = spots.iter().map(|&[x, y, z]| input.edge(x, y, z)).collect();
    let mut part = input.part;
    if case.word("kind") == "slanted" {
        // The ellipse may come in more than one piece: all that goes on from the one found
        edges = feature::tangent_chain(&part.shapes, &part.topology, &edges)?;
    }
    let rounding = Rounding { edges, radius: Radius::Chord(case.number("chord")), smooth: false };
    let body = fillet(&mut part.shapes, &part.body, &part.topology, &[rounding], true)?;
    let shapes: &Shapes = &part.shapes;
    let ours = ours::body(shapes, &body)?;
    if case.word("kind") != "slanted" {
        return Ok(ours);
    }
    // On the spline surface the box of the mesh is short by up to the 0.002 mm of the facets: see `exact_box`
    exact_box(shapes, &body, ours)
}

#[test]
fn chord() {
    compare("roundings-rules_chord", made);
}
