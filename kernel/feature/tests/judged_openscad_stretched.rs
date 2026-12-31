// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Stretched, sheared, mirrored and resized bodies against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, cut, topology};
use feature::deform::transformed;
use feature::{Axis, End, Radius, Rounding, cone, cuboid, fillet, resized, sphere, torus};
use geom::Frame;
use judged::Case;
use num::{Matrix, Result, Vec3};

fn point(list: [f64; 3]) -> Vec3 {
    Vec3::new(list[0], list[1], list[2])
}

/// A box from its corner `at`.
fn block(shapes: &mut Shapes, at: Vec3, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)
}

fn round(shapes: &mut Shapes, at: Vec3, low: f64, high: f64, h: f64) -> Result<Body> {
    cone(shapes, End { centre: at, radius: low }, End { centre: at + Vec3::Z * h, radius: high })
}

fn build(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let name = case.name.as_str();
    let at = || point(case.three("at"));
    if name.starts_with("box") || name.starts_with("thin") || matches!(name, "resize_box" | "resize_auto_one") {
        return block(shapes, at(), point(case.three("size")));
    }
    if name.starts_with("cylinder") || name == "resize_cylinder" {
        return round(shapes, at(), case.number("r"), case.number("r"), case.number("h"));
    }
    if name.starts_with("ball") || name == "resize_ball" {
        return sphere(shapes, at(), case.number("r"));
    }
    if name.starts_with("ring") {
        let axis = Axis { origin: at(), direction: Vec3::Z };
        return torus(shapes, &axis, case.number("ring"), case.number("tube"));
    }
    if name.starts_with("cone") {
        return round(shapes, at(), case.number("r1"), case.number("r2"), case.number("h"));
    }
    let size = point(case.three("size"));
    let whole = block(shapes, Vec3::ZERO, size)?;
    if name == "rounded_box" {
        let parts = topology(shapes, &whole)?;
        let edges = (0..parts.edges.len() as u32).collect();
        let all = Rounding { edges, radius: Radius::Constant(case.number("r")), smooth: false };
        return fillet(shapes, &whole, &parts, &[all], true);
    }
    let drill =
        round(shapes, Vec3::new(size.x / 2.0, size.y / 2.0, -1.0), case.number("r"), case.number("r"), size.z + 2.0)?;
    cut(shapes, &whole, &[&drill])
}

fn matrix(case: &Case) -> Matrix {
    let rows = case.rows("matrix");
    let column = |i: usize| Vec3::new(rows[0][i], rows[1][i], rows[2][i]);
    Matrix { x: column(0), y: column(1), z: column(2), origin: column(3) }
}

#[test]
fn openscad_stretched() {
    judged::compare("openscad_stretched", |case| {
        let mut shapes = Shapes::default();
        let body = build(&mut shapes, case)?;
        let made = if case.name.starts_with("resize") {
            let auto = case.three("auto").map(|a| a > 0.5);
            let parts = topology(&shapes, &body)?;
            resized(&mut shapes, &body, &parts, case.three("wanted"), auto)?
        } else {
            transformed(&mut shapes, &body, &matrix(case))?
        };
        ours::body(&shapes, &made)
    });
}
