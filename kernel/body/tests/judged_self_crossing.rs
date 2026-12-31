// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `crosses_itself` against what OpenCascade and OpenSCAD say (`cases/judged/self-crossing.txt`). The one number of a
//! case is `crosses`: 1 where the body crosses itself, 0 where it is sound or only touches itself.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[allow(dead_code)]
#[path = "itself/shapes.rs"]
mod shapes;

use body::{Body, Shapes, crosses_itself, cut, topology, uncrossed};
use feature::{Axis, End, Radius, Rounding, cone, cuboid, fillet, moved, sphere, torus};
use geom::Frame;
use judged::{Case, Ours};
use num::{Matrix, Result, Vec3};
use shapes::{block, heap, triangles, v};
use std::f64::consts::{FRAC_PI_2, TAU};

#[test]
fn self_crossing() {
    judged::compare("self-crossing", |case| {
        let mut shapes = Shapes::default();
        let body = build(&mut shapes, case)?;
        let body = moved(&mut shapes, &body, &place(case))?;
        let found = crosses_itself(&shapes, &body)?;
        // The quick check has to say the same as the full search; 2 where it does not
        let crosses = match (found.is_empty(), uncrossed(&shapes, &body).is_ok()) {
            (true, true) => 0.0,
            (false, false) => 1.0,
            _ => 2.0,
        };
        Result::Ok(Ours::numbers(&[("crosses", crosses)]))
    });
}

fn point(numbers: [f64; 3]) -> Vec3 {
    v(numbers[0], numbers[1], numbers[2])
}

/// Turned around the axis `turn[..3]` through the origin by `turn[3]` degrees, then moved to `at`.
fn place(case: &Case) -> Matrix {
    let turn = case.list("turn");
    let axis = v(turn[0], turn[1], turn[2]).unit().unwrap();
    let (s, c) = turn[3].to_radians().sin_cos();
    let turned = |p: Vec3| p * c + axis.cross(p) * s + axis * (axis.dot(p) * (1.0 - c));
    Matrix { x: turned(Vec3::X), y: turned(Vec3::Y), z: turned(Vec3::Z), origin: point(case.three("at")) }
}

fn build(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let name = case.name.as_str();
    Ok(match name {
        _ if name.starts_with("corner_") => pulled(shapes, case.number("size"), point(case.three("tip"))),
        _ if name.starts_with("bend_") => pipe(shapes, case),
        "prism_over_an_eight" => eight(shapes, case.number("size"), case.number("height")),
        _ if name.starts_with("rings_") => {
            let ([major, minor], [other, thin]) = (case.two("ring"), case.two("other"));
            let one = torus(shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, major, minor)?;
            let axis = Axis { origin: point(case.three("centre")), direction: Vec3::Y };
            let two = torus(shapes, &axis, other, thin)?;
            heap(&[&one, &two])
        }
        _ if name.starts_with("blocks_") => {
            let low = point(case.three("low"));
            let one = block(shapes, Vec3::ZERO, point(case.three("size")));
            let two = block(shapes, low, low + point(case.three("other")));
            heap(&[&one, &two])
        }
        "rod_through_a_ball" => {
            let (radius, half) = (case.number("rod"), case.number("length") / 2.0);
            let ball = sphere(shapes, Vec3::ZERO, case.number("r"))?;
            let rod = rod(shapes, v(0.0, 0.0, -half), v(0.0, 0.0, half), radius)?;
            heap(&[&ball, &rod])
        }
        "rod_0_01_deep_in_a_plate" | "rod_on_a_plate" => {
            let (radius, half) = (case.number("r"), case.number("length") / 2.0);
            let height = case.three("plate")[2] + radius - case.number("depth");
            let plate = plate(shapes, case);
            let rod = rod(shapes, v(-half, 0.0, height), v(half, 0.0, height), radius)?;
            heap(&[&plate, &rod])
        }
        "ball_on_a_face" => {
            let radius = case.number("r");
            let plate = plate(shapes, case);
            let ball = sphere(shapes, v(2.0, 3.0, case.three("plate")[2] + radius), radius)?;
            heap(&[&plate, &ball])
        }
        "pin_that_fills_its_hole" | "pin_0_01_too_thick" => {
            let height = case.three("plate")[2];
            let holed = holed(shapes, case)?;
            let pin = rod(shapes, v(0.0, 0.0, -3.0), v(0.0, 0.0, height + 3.0), case.number("pin"))?;
            heap(&[&holed, &pin])
        }
        "hollow_block" => {
            let (size, wall) = (point(case.three("size")), case.number("wall"));
            let outer = block(shapes, Vec3::ZERO, size);
            let room = v(wall, wall, wall);
            let inner = block(shapes, room, size - room);
            cut(shapes, &outer, &[&inner])?
        }
        "plate_with_a_hole" => holed(shapes, case)?,
        "ring" => {
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            torus(shapes, &axis, case.number("ring"), case.number("tube"))?
        }
        "rounded_block" => {
            let size = point(case.three("size"));
            let block = cuboid(shapes, &Frame { origin: size * 0.5, ..Frame::WORLD }, size)?;
            let parts = topology(shapes, &block)?;
            let edges = (0..parts.edges.len() as u32).collect();
            let rounding = Rounding { edges, radius: Radius::Constant(case.number("r")), smooth: false };
            fillet(shapes, &block, &parts, &[rounding], true)?
        }
        _ => panic!("a case without a body: {name}"),
    })
}

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

/// The plate stands on z = 0 with its middle on the axis z.
fn plate(shapes: &mut Shapes, case: &Case) -> Body {
    let [x, y, z] = case.three("plate");
    block(shapes, v(-x / 2.0, -y / 2.0, 0.0), v(x / 2.0, y / 2.0, z))
}

fn holed(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let height = case.three("plate")[2];
    let plate = plate(shapes, case);
    let tool = rod(shapes, v(0.0, 0.0, -1.0), v(0.0, 0.0, height + 1.0), case.number("hole"))?;
    cut(shapes, &plate, &[&tool])
}

/// A block whose corner at (size, size, size) went to `tip`, with its flat faces divided from there.
fn pulled(shapes: &mut Shapes, size: f64, tip: Vec3) -> Body {
    let mut points: Vec<Vec3> =
        (0..8).map(|i| v(f64::from(i & 1), f64::from(i >> 1 & 1), f64::from(i >> 2)) * size).collect();
    points[7] = tip;
    let list = [
        [0, 2, 3],
        [0, 3, 1],
        [0, 1, 5],
        [0, 5, 4],
        [0, 4, 6],
        [0, 6, 2],
        [7, 6, 4],
        [7, 4, 5],
        [7, 5, 1],
        [7, 1, 3],
        [7, 3, 2],
        [7, 2, 6],
    ];
    triangles(shapes, &points, &list)
}

/// A prism over the outline 0,0 - s,s - s,0 - 0,s, which crosses itself in the middle.
fn eight(shapes: &mut Shapes, size: f64, height: f64) -> Body {
    let outline = [(0.0, 0.0), (size, size), (size, 0.0), (0.0, size)];
    let points: Vec<Vec3> = [0.0, height].iter().flat_map(|z| outline.map(|(x, y)| v(x, y, *z))).collect();
    let mut list = vec![[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7]];
    for i in 0..4 {
        let k = (i + 1) % 4;
        list.extend([[i, k, k + 4], [i, k + 4, i + 4]]);
    }
    triangles(shapes, &points, &list)
}

/// A round rod of the radius `tube`, bent by 90 degrees around the axis z with the radius `ring`, with a straight piece
/// of the length `straight` at both ends, all in facets: a torus of ours takes no tube that is thicker than its ring.
fn pipe(shapes: &mut Shapes, case: &Case) -> Body {
    let (ring, tube, straight) = (case.number("ring"), case.number("tube"), case.number("straight"));
    let (n, m) = (case.number("around") as u32, case.number("along") as u32);
    let circle: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let (s, c) = (TAU * f64::from(i) / f64::from(n)).sin_cos();
            (ring + tube * c, tube * s)
        })
        .collect();
    let mut points: Vec<Vec3> = circle.iter().map(|&(rho, z)| v(rho, -straight, z)).collect();
    for j in 0..=m {
        let (s, c) = (FRAC_PI_2 * f64::from(j) / f64::from(m)).sin_cos();
        points.extend(circle.iter().map(|&(rho, z)| v(rho * c, rho * s, z)));
    }
    points.extend(circle.iter().map(|&(rho, z)| v(-straight, rho, z)));
    let last = points.len() as u32 / n - 1;
    let mut list = Vec::new();
    for k in 0..last {
        for i in 0..n {
            let (a, b) = (k * n + i, k * n + (i + 1) % n);
            let (c, d) = (b + n, a + n);
            list.extend([[a, c, b], [a, d, c]]);
        }
    }
    for i in 1..n - 1 {
        list.extend([[0, i, i + 1], [last * n, last * n + i + 1, last * n + i]]);
    }
    triangles(shapes, &points, &list)
}
