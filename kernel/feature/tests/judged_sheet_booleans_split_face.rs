// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces divided by curves, planes, sketches, surface bodies and solids, against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod sheet_booleans;

use body::{Body, Shapes, measure, topology};
use feature::{Axis, End, FaceKnife, cone, sphere, split_face, torus};
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};
use sheet_booleans::{arc, block, line, pin, vec, wall};
use sketch::Border;

/// The body of the case, moved by `at`.
fn target(shapes: &mut Shapes, case: &Case, at: Vec3) -> Result<Body> {
    let row = case.list("body");
    let n = &row[1..];
    match row[0] as u32 {
        1 => block(shapes, &n[3..6], &[n[0] + at.x, n[1] + at.y, n[2] + at.z]),
        2 => pin(shapes, n[0], n[1], &[at.x, at.y, at.z], Vec3::Z),
        3 => sphere(shapes, at, n[0]),
        4 => {
            let end = |z: f64, radius: f64| End { centre: at + Vec3::new(0.0, 0.0, z), radius };
            cone(shapes, end(0.0, n[0]), end(n[2], n[1]))
        }
        _ => torus(shapes, &Axis { origin: at, direction: Vec3::Z }, n[0], n[1]),
    }
}

/// Lines from point to point, and arcs by their centre, axis, direction of 0, radius and angles in degrees.
fn curves(rows: &[Vec<f64>]) -> Vec<Segment> {
    let one = |row: &Vec<f64>| {
        let n = &row[1..];
        if row[0] as u32 == 0 {
            return line(vec(&n[0..3]), vec(&n[3..6]));
        }
        let (origin, z, x) = (vec(&n[0..3]), vec(&n[3..6]), vec(&n[6..9]));
        let frame = Frame { origin, x, y: z.cross(x), z };
        let curve = Curve::Circle { frame, radius: n[9] };
        Segment { curve, start: n[10].to_radians(), end: n[11].to_radians() }
    };
    rows.iter().map(one).collect()
}

/// The outlines of a sketch: rows of the number of the outline, then a line or an arc in its plane.
fn outlines(rows: &[Vec<f64>]) -> Vec<Border> {
    let mut all: Vec<Border> = Vec::new();
    for row in rows {
        let (number, n) = (row[0] as usize, &row[2..]);
        if number == all.len() {
            all.push(Vec::new());
        }
        let segment = match row[1] as u32 {
            0 => line(Vec3::new(n[0], n[1], 0.0), Vec3::new(n[2], n[3], 0.0)),
            _ => arc(n[0], n[1], n[2], n[3], n[4]).remove(0).1,
        };
        let outline = &mut all[number];
        outline.push((outline.len() as u32, segment));
    }
    all
}

/// The tool body: a block, a pin, or walls on lines.
fn tool(shapes: &mut Shapes, rows: &[Vec<f64>]) -> Result<Body> {
    let n = &rows[0][1..];
    match rows[0][0] as u32 {
        3 => block(shapes, &n[3..6], &n[0..3]),
        4 => pin(shapes, n[3], n[4], &n[0..3], Vec3::Z),
        _ => {
            let segment = |row: &Vec<f64>| line(Vec3::new(row[1], row[2], 0.0), Vec3::new(row[3], row[4], 0.0));
            let border = rows.iter().enumerate().map(|(i, row)| (i as u32, segment(row))).collect();
            wall(shapes, Frame::WORLD, border, rows[0][5], rows[0][6])
        }
    }
}

fn plane_of(n: &[f64]) -> Result<Frame> {
    Frame::around(vec(&n[0..3]), vec(&n[3..6])).ok_or(Error::broken("no frame"))
}

/// Our function on all faces, or on those whose middles are nearest to the points of `chosen`.
fn divide(shapes: &mut Shapes, body: &Body, chosen: &[Vec<f64>], knife: FaceKnife) -> Result<Body> {
    let parts = topology(shapes, body)?;
    let nearest = |p: &Vec<f64>| {
        let far = |i: &u32| (parts.faces[*i as usize].centre - vec(p)).length();
        (0..parts.faces.len() as u32).min_by(|a, b| far(a).total_cmp(&far(b))).expect("a face")
    };
    let faces: Vec<u32> = chosen.iter().map(nearest).collect();
    split_face(shapes, body, &parts, &faces, knife)
}

#[test]
fn split_face_of_a_body() {
    judged::compare("sheet-booleans-split-face", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let flags = case.list("extra");
        let names = ["at", "chosen", "plane2", "pick"];
        let extra = |name: &str| names.iter().zip(&flags).any(|(n, &flag)| *n == name && flag > 0.0);
        let at = if extra("at") { vec(&case.list("at")) } else { Vec3::ZERO };
        let body = target(&mut shapes, case, at)?;
        let chosen = if extra("chosen") { vec![case.list("chosen")] } else { Vec::new() };
        let made = match case.word("knife") {
            "curves" => divide(&mut shapes, &body, &chosen, FaceKnife::Curves(&curves(&case.rows("curves"))))?,
            "plane" => {
                let plane = plane_of(&case.list("plane"))?;
                divide(&mut shapes, &body, &chosen, FaceKnife::Plane(&plane))?
            }
            "tool" => {
                let knife = tool(&mut shapes, &case.rows("tool"))?;
                divide(&mut shapes, &body, &chosen, FaceKnife::Body(&knife))?
            }
            _ => {
                let n = case.list("place");
                let (x, z) = (vec(&n[3..6]), vec(&n[6..9]));
                let place = Frame { origin: vec(&n[0..3]), x, y: z.cross(x), z };
                let borders = outlines(&case.rows("sketch"));
                divide(&mut shapes, &body, &chosen, FaceKnife::Sketch(&place, &borders))?
            }
        };
        let made = if extra("plane2") {
            let plane = plane_of(&case.list("plane2"))?;
            divide(&mut shapes, &made, &[], FaceKnife::Plane(&plane))?
        } else {
            made
        };
        numbers(&shapes, &made, extra("pick").then(|| vec(&case.list("pick"))))
    });
}

/// The number of faces, their areas with the middles (the largest first), the length of all edges, the volume.
fn numbers(shapes: &Shapes, body: &Body, pick: Option<Vec3>) -> Result<Ours> {
    let parts = topology(shapes, body)?;
    let mut faces: Vec<(f64, Vec3)> = parts.faces.iter().map(|f| (f.area, f.centre)).collect();
    let key = |f: &(f64, Vec3)| {
        let round = |x: f64| (x * 1000.0).round();
        [-round(f.0), round(f.1.x), round(f.1.y), round(f.1.z)]
    };
    faces.sort_by(|a, b| key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal));
    let mut values = vec![
        ("count".to_string(), faces.len() as f64),
        ("length".to_string(), parts.edges.iter().map(|e| e.curve.length()).sum()),
        ("total".to_string(), faces.iter().map(|f| f.0).sum()),
        ("volume".to_string(), measure(shapes, body)?.volume),
    ];
    for (i, (area, c)) in faces.iter().enumerate() {
        for (name, x) in [("area", *area), ("x", c.x), ("y", c.y), ("z", c.z)] {
            values.push((format!("{name}{}", i + 1), x));
        }
    }
    if let Some(pick) = pick {
        let far = |f: &&(f64, Vec3)| (f.1 - pick).length();
        let piece = faces.iter().min_by(|a, b| far(a).total_cmp(&far(b))).ok_or(Error::broken("no face"))?;
        values.push(("piece".to_string(), piece.0));
    }
    Ok(Ours { values: values.into_iter().map(|(name, x)| (name, vec![x])).collect(), ..Ours::default() })
}
