// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Mirroring against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged/patterns_mirror.txt`.

#[path = "patterns/build.rs"]
mod build;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, cut, intersect, join};
use build::{at, plane, polygon, prism, rod};
use feature::{End, cone, copies, joined, mirror, mirrored, sphere, torus};
use geom::Frame;
use num::{Error, Fault, Matrix, Result, Vec3};

fn three(n: &[f64], from: usize) -> [f64; 3] {
    [n[from], n[from + 1], n[from + 2]]
}

/// One row of a body: `[what, kind, numbers...]`; see `ops/patterns_mirror.py`.
fn solid(shapes: &mut Shapes, row: &[f64]) -> Result<Body> {
    let n = &row[2..];
    match row[1] as u32 {
        0 => build::block(shapes, three(n, 0), three(n, 3)),
        1 => rod(shapes, at(three(n, 0)), at(three(n, 3)), n[6]),
        2 => {
            let end = |from: usize, radius: f64| End { centre: at(three(n, from)), radius };
            cone(shapes, end(0, n[6]), end(3, n[7]))
        }
        3 => {
            let corners: Vec<Vec3> = n[2..].chunks(2).map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
            prism(shapes, &[polygon(&corners)], n[0], n[1])
        }
        4 => sphere(shapes, at(three(n, 0)), n[3]),
        5 => torus(shapes, &build::axis(three(n, 0), three(n, 3))?, n[6], n[7]),
        other => Err(Error::argument(format!("there is no kind of solid {other}"))),
    }
}

fn built(shapes: &mut Shapes, rows: &[Vec<f64>]) -> Result<Body> {
    let mut body = solid(shapes, &rows[0])?;
    for row in &rows[1..] {
        let tool = solid(shapes, row)?;
        body = match row[0] as u32 {
            0 => join(shapes, &[&body, &tool])?,
            1 => cut(shapes, &body, &[&tool])?,
            _ => intersect(shapes, &body, &tool)?,
        };
    }
    Ok(body)
}

fn planes(origins: &[Vec<f64>], normals: &[Vec<f64>]) -> Result<Vec<Frame>> {
    origins.iter().zip(normals).map(|(o, n)| plane(three(o, 0), three(n, 0))).collect()
}

fn check(operation: &str) {
    judged::compare(operation, |case| {
        let mut shapes = Shapes::default();
        let mut body = built(&mut shapes, &case.rows("body"))?;
        for plane in planes(&case.rows("at"), &case.rows("normal"))? {
            body = match case.word("mode") {
                "image" => copies(&mut shapes, &body, &[mirror(&plane)?])?.remove(0),
                _ => mirrored(&mut shapes, &body, &plane)?,
            };
        }
        ours::body(&shapes, &body)
    });
}

#[test]
fn patterns_mirror() {
    check("patterns_mirror");
}

/// As the judges see it, unchanged; it fails.
#[test]
#[ignore = "open: the judges count an edge in which two solids meet once, the kernel twice"]
fn patterns_open_mirror() {
    check("patterns_open_mirror");
}

#[test]
fn wrong_mirrors() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = build::block(&mut shapes, [2.0, 3.0, 4.0], [1.0, 0.0, 0.0])?;
    for wrong in [Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.0), Vec3::new(f64::NAN, 0.0, 1.0)] {
        let error = mirror(&Frame { z: wrong, ..Frame::WORLD }).unwrap_err();
        assert!(error.fault == Fault::Argument && error.text.contains("normal"), "{error}");
        let error = mirrored(&mut shapes, &body, &Frame { z: wrong, ..Frame::WORLD }).unwrap_err();
        assert_eq!(error.fault, Fault::Argument);
    }
    let far = Frame { origin: Vec3::new(f64::INFINITY, 0.0, 0.0), ..Frame::WORLD };
    assert_eq!(mirrored(&mut shapes, &body, &far).unwrap_err().fault, Fault::Argument);
    let stretched = Matrix { x: Vec3::new(2.0, 0.0, 0.0), ..Matrix::IDENTITY };
    let error = copies(&mut shapes, &body, &[stretched]).unwrap_err();
    assert!(error.fault == Fault::Refused && error.text.contains("stretched"), "{error}");
    let image = mirror(&Frame::WORLD)?;
    let error = joined(&mut shapes, &[&body], &[image, Matrix::IDENTITY]).unwrap_err();
    assert!(error.fault == Fault::Argument && error.text.contains("identity"), "{error}");
    assert_eq!(joined(&mut shapes, &[&body], &[]).unwrap_err().fault, Fault::Argument);
    Ok(())
}
