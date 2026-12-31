// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Uneven and even scaling, shears and mirrors against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, cut, join};
use feature::deform::{scale_along, transformed};
use feature::{Axis, End, Extrude, cone, cuboid, extrude, moved, scale, sphere, torus};
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours, compare};
use num::{Matrix, Result, Vec3};

fn vector(p: &[f64]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// Whether the file with the cases gives this case such a parameter.
fn has(case: &Case, name: &str) -> bool {
    let path = format!("{}/../cases/judged/{}.txt", env!("CARGO_MANIFEST_DIR"), case.operation);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let own = text.lines().skip_while(|line| line.strip_prefix("case ") != Some(&case.name));
    let word = format!("param {name} ");
    own.take_while(|line| *line != "end").any(|line| line.starts_with(&word))
}

/// The rows of a list; none if the case does not have it.
fn rows(case: &Case, name: &str) -> Vec<Vec<f64>> {
    if has(case, name) { case.rows(name) } else { Vec::new() }
}

/// The body that the lists of a case describe, see `ops/deform_help`.
fn solid(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let parts = pieces(shapes, case, "")?;
    let whole = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let less = pieces(shapes, case, "no_")?;
    if less.is_empty() { Ok(whole) } else { cut(shapes, &whole, &less.iter().collect::<Vec<_>>()) }
}

fn pieces(shapes: &mut Shapes, case: &Case, before: &str) -> Result<Vec<Body>> {
    let list = |name: &str| rows(case, &format!("{before}{name}"));
    let mut parts = Vec::new();
    for b in list("boxes") {
        let (at, size) = (vector(&b), vector(&b[3..]));
        parts.push(cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)?);
    }
    for c in list("cones") {
        let (at, along) = (vector(&c), vector(&c[3..]).unit().expect("an axis"));
        parts.push(cone(shapes, End { centre: at, radius: c[6] }, End { centre: at + along * c[8], radius: c[7] })?);
    }
    for b in list("balls") {
        parts.push(sphere(shapes, vector(&b), b[3])?);
    }
    for r in list("rings") {
        let axis = Axis { origin: vector(&r), direction: vector(&r[3..]).unit().expect("an axis") };
        parts.push(torus(shapes, &axis, r[6], r[7])?);
    }
    let outline = list("outline");
    if !outline.is_empty() {
        let corners: Vec<Vec3> = outline.iter().map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
        let sides = (0..corners.len()).map(|i| {
            let way = corners[(i + 1) % corners.len()] - corners[i];
            let curve = Curve::Line { origin: corners[i], direction: way.unit().expect("two corners") };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        });
        let borders = [sides.collect()];
        let (place, end) = (Frame::WORLD, case.number(&format!("{before}height")));
        parts.push(extrude(
            shapes,
            &Extrude { place, borders: &borders, start: 0.0, end, taper: [0.0; 2], solid: true },
        )?);
    }
    Ok(parts)
}

#[test]
fn affine() {
    compare("deform_affine", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let body = solid(&mut shapes, case)?;
        let matrix = if has(case, "factors") {
            scale_along(&Frame::WORLD, case.three("factors"))?
        } else {
            let m = case.rows("matrix");
            let column = |i: usize| Vec3::new(m[0][i], m[1][i], m[2][i]);
            Matrix { x: column(0), y: column(1), z: column(2), origin: column(3) }
        };
        let new = transformed(&mut shapes, &body, &matrix)?;
        ours::body(&shapes, &new)
    });
}

#[test]
fn even() {
    compare("deform_even", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let body = solid(&mut shapes, case)?;
        let change = scale(vector(&case.three("centre")), case.number("factor"))?;
        let new = moved(&mut shapes, &body, &change)?;
        ours::body(&shapes, &new)
    });
}
