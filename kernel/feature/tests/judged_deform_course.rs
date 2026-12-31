// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bend, twist, taper and stretch against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, cut, join};
use feature::deform::{Between, Deformed, bend, stretch, taper, twist};
use feature::{Axis, End, Extrude, cone, cuboid, extrude, moved, sphere, torus};
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours, compare};
use num::{Matrix, Result, Vec3};

/// The largest distance to the exact shape that the cases ask for, in millimetres.
const WITHIN: f64 = 1e-4;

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

/// Builds the part of each case where its frame is, changes it between the two heights, and compares.
fn course(name: &str, change: impl Fn(&mut Shapes, &Body, &Between, &Case) -> Result<Deformed>) {
    compare(name, |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let origin = if has(case, "origin") { vector(&case.three("origin")) } else { Vec3::ZERO };
        let x = if has(case, "x") { vector(&case.three("x")) } else { Vec3::X };
        let z = if has(case, "z") { vector(&case.three("z")) } else { Vec3::Z };
        let frame = Frame { origin, x, y: z.cross(x), z };
        let mut body = solid(&mut shapes, case)?;
        if frame != Frame::WORLD {
            let place = Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
            body = moved(&mut shapes, &body, &place)?;
        }
        let part = Between { frame, from: case.number("start"), to: case.number("end") };
        let new = change(&mut shapes, &body, &part, case)?;
        assert!(new.gap <= WITHIN, "{}: a gap of {}", case.name, new.gap);
        ours::body(&shapes, &new.body)
    });
}

#[test]
fn bent() {
    course("deform_bend", |shapes, body, part, case| {
        bend(shapes, body, part, case.number("angle").to_radians(), WITHIN)
    });
}

#[test]
fn twisted() {
    course("deform_twist", |shapes, body, part, case| {
        twist(shapes, body, part, case.number("angle").to_radians(), WITHIN)
    });
}

#[test]
fn tapered() {
    course("deform_taper", |shapes, body, part, case| taper(shapes, body, part, case.two("factors"), WITHIN));
}

#[test]
fn stretched() {
    course("deform_stretch", |shapes, body, part, case| {
        Ok(Deformed { body: stretch(shapes, body, part, case.number("factor"))?, gap: 0.0 })
    });
}
