// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings beside a hole, joined strips, many bodies, faces that are nearly the same and parts far away.

use crate::judged::Case;
use crate::make::{arc, block, line, outline, pushed, rod, rounded, v};
use crate::turned;
use body::{Body, Mesh, Shapes, cut, join};
use feature::{PathCorners, Pipe, PipeSection};
use geom::Segment;
use num::{Matrix, Result, Vec3};
use std::f64::consts::PI;

fn drill(shapes: &mut Shapes, case: &Case, body: &Body) -> Result<Body> {
    let [x, y] = case.two("at");
    let high = case.three("size")[2];
    let tool = rod(shapes, v(x, y, -2.0), v(x, y, high + 2.0), case.number("hole"));
    cut(shapes, body, &[&tool])
}

fn round_front(shapes: &mut Shapes, case: &Case, body: &Body) -> Result<Body> {
    let high = case.three("size")[2];
    rounded(shapes, body, case.number("round"), |p| p.y.abs() < 1e-6 && (p.z - high).abs() < 1e-6)
}

fn plate(shapes: &mut Shapes, case: &Case) -> Body {
    let [w, d, h] = case.three("size");
    block(shapes, Vec3::ZERO, v(w, d, h))
}

/// A disk of sectors, each made alone.
fn hub(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (r, h, count) = (case.number("r"), case.number("h"), case.number("count") as u32);
    let step = 2.0 * PI / f64::from(count);
    let sectors: Vec<Body> = (0..count)
        .map(|i| {
            let (from, to) = (step * f64::from(i), step * f64::from(i + 1));
            let curve = arc(0.0, 0.0, r, from, to);
            let (start, end) = (curve.start_point(), curve.end_point());
            let border = outline(vec![line(Vec3::ZERO, start), curve, line(end, Vec3::ZERO)]);
            pushed(shapes, &[border], 0.0, h)
        })
        .collect();
    join(shapes, &sectors.iter().collect::<Vec<_>>())
}

fn strips(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (wide, long, high) = (case.number("wide"), case.number("long"), case.number("high"));
    let parts: Vec<Body> = (0..case.number("count") as u32)
        .map(|i| {
            let x = f64::from(i) * wide;
            block(shapes, v(x, 0.0, 0.0), v(x + wide, long, high))
        })
        .collect();
    join(shapes, &parts.iter().collect::<Vec<_>>())
}

/// Balls that lie apart as one body; nothing is joined.
fn balls(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (wide, apart) = (case.number("wide") as u32, case.number("apart"));
    let mut mesh = Mesh::default();
    for i in 0..case.number("count") as u32 {
        let centre = v(f64::from(i % wide) * apart, f64::from(i / wide) * apart, 0.0);
        let ball = feature::sphere(shapes, centre, case.number("r"))?;
        let before = mesh.points.len() as u32;
        mesh.points.extend(ball.mesh.points);
        mesh.triangles.extend(ball.mesh.triangles.iter().map(|t| t.map(|corner| corner + before)));
        mesh.surfaces.extend(ball.mesh.surfaces);
    }
    Ok(Body { mesh, solid: true })
}

/// A round wire along straight pieces, each turned by `bend` degrees from the one before.
fn chain(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (bend, long) = (case.number("bend").to_radians(), case.number("long"));
    let mut at = Vec3::ZERO;
    let path: Vec<Segment> = (0..case.number("pieces") as u32)
        .map(|i| {
            let (sin, cos) = (bend * f64::from(i)).sin_cos();
            let next = at + v(cos, sin, 0.0) * long;
            let piece = line(at, next);
            at = next;
            piece
        })
        .collect();
    let step = Pipe {
        path: &path,
        section: PipeSection::Round,
        size: 2.0 * case.number("r"),
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    feature::pipe(shapes, &step)
}

/// Turned by `angle` degrees about `axis` through the origin and then moved to `at`.
fn far(shapes: &mut Shapes, case: &Case, body: &Body) -> Result<Body> {
    let [x, y, z] = case.three("axis");
    let k = v(x, y, z) / v(x, y, z).length();
    let (sin, cos) = case.number("angle").to_radians().sin_cos();
    let turn = |p: Vec3| p * cos + k.cross(p) * sin + k * (k.dot(p) * (1.0 - cos));
    let [x, y, z] = case.three("at");
    let matrix = Matrix { x: turn(Vec3::X), y: turn(Vec3::Y), z: turn(Vec3::Z), origin: v(x, y, z) };
    feature::moved(shapes, body, &matrix)
}

pub fn make(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    match case.name.as_str() {
        "fillet_beside_hole" => {
            let plate = plate(shapes, case);
            let holed = drill(shapes, case, &plate)?;
            round_front(shapes, case, &holed)
        }
        "fillet_into_hole" => {
            let plate = plate(shapes, case);
            let round = round_front(shapes, case, &plate)?;
            drill(shapes, case, &round)
        }
        "hub_of_sectors" => hub(shapes, case),
        "joined_strips" => strips(shapes, case),
        "many_balls" => balls(shapes, case),
        "chain_bent" | "chain_long" => chain(shapes, case),
        "far_head" => {
            let head = turned::head(shapes, case)?;
            far(shapes, case, &head)
        }
        "far_lemon_band" => {
            let lemon = turned::fruit(shapes, case)?;
            far(shapes, case, &lemon)
        }
        name => panic!("no body for the case {name}"),
    }
}
