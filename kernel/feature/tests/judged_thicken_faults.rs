// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Thicken on folded, bowed and trimmed sheets against OpenCascade and OpenSCAD: the cases `thicken-faults` of
//! `kernel/cases/judged`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::faces::Piece;
use body::measure::{Bounds, Patch};
use body::{Body, Shapes, topology};
use feature::surface::stitch_pieces;
use feature::{Axis, Revolve, revolve, thicken};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use judged::{Case, Ours, compare};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::{PI, TAU};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: v(x, y, 0.0), ..Frame::WORLD }, radius }, start, end }
}

fn whole_numbers(case: &Case, name: &str) -> Vec<usize> {
    case.list(name).iter().map(|x| *x as usize).collect()
}

/// A flat face with straight borders, counter-clockwise as seen from its front.
fn flat(corners: &[Vec3]) -> Result<Piece> {
    let origin = corners[0];
    let sum = corners.windows(2).fold(Vec3::ZERO, |sum, two| sum + (two[0] - origin).cross(two[1] - origin));
    let frame = Frame::new(origin, sum, corners[1] - origin).expect("a frame");
    let next = corners.iter().cycle().skip(1);
    let borders = vec![corners.iter().zip(next).map(|(a, b)| line(*a, *b)).collect()];
    Ok(Piece { surface: Surface::Plane { frame }, borders })
}

fn net(case: &Case) -> SplineSurface {
    let (degree, count) = (whole_numbers(case, "degree"), whole_numbers(case, "count"));
    let numbers = case.list("points");
    // The file goes along u first, the surface along v
    let point = |i: usize, j: usize| {
        let at = 3 * (j * count[0] + i);
        v(numbers[at], numbers[at + 1], numbers[at + 2])
    };
    SplineSurface {
        degree_u: degree[0],
        degree_v: degree[1],
        knots_u: case.list("knots_u"),
        knots_v: case.list("knots_v"),
        points: (0..count[0]).flat_map(|i| (0..count[1]).map(move |j| (i, j))).map(|(i, j)| point(i, j)).collect(),
        weights: Vec::new(),
    }
}

/// The line, counter-clockwise in the half plane of x and z, turned around z.
fn turned(line: Segment, angle: f64) -> Result<(Shapes, Body)> {
    let mut shapes = Shapes::default();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: v(0.0, -1.0, 0.0) };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let borders = [vec![(0, line)]];
    let step = Revolve { place, borders: &borders, axis, start: 0.0, end: angle.to_radians(), solid: false };
    let body = revolve(&mut shapes, &step)?;
    Ok((shapes, body))
}

/// A rectangle with round corners around the origin.
fn rounded(size: &[f64]) -> Vec<Segment> {
    let (x, y, r) = (size[0] / 2.0, size[1] / 2.0, size[2]);
    let (a, b) = (x - r, y - r);
    vec![
        line(v(x, -b, 0.0), v(x, b, 0.0)),
        arc(a, b, r, 0.0, PI / 2.0),
        line(v(a, y, 0.0), v(-a, y, 0.0)),
        arc(-a, b, r, PI / 2.0, PI),
        line(v(-x, b, 0.0), v(-x, -b, 0.0)),
        arc(-a, -b, r, PI, 1.5 * PI),
        line(v(-a, -y, 0.0), v(a, -y, 0.0)),
        arc(a, -b, r, 1.5 * PI, TAU),
    ]
}

/// The surface body of a case: the same words as in `judges/ops/thicken-faults.py`.
fn sheet(case: &Case) -> Result<(Shapes, Body)> {
    let pieces = match case.word("shape") {
        "polygons" => {
            let points: Vec<Vec3> = case.list("points").chunks(3).map(|p| v(p[0], p[1], p[2])).collect();
            let mut numbers = whole_numbers(case, "faces").into_iter();
            let counts = whole_numbers(case, "counts");
            let faces =
                counts.iter().map(|count| flat(&numbers.by_ref().take(*count).map(|i| points[i]).collect::<Vec<_>>()));
            faces.collect::<Result<Vec<_>>>()?
        }
        "cone" => {
            let (half_angle, slant) = (case.number("half_angle").to_radians(), case.number("slant"));
            let (radius, height) = (slant * half_angle.sin(), slant * half_angle.cos());
            let frame = Frame { origin: v(0.0, 0.0, height), ..Frame::WORLD };
            let angle = case.number("angle").to_radians();
            let rim = Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: angle };
            let sides = vec![line(Vec3::ZERO, rim.end_point()), rim.reversed(), line(rim.start_point(), Vec3::ZERO)];
            vec![Piece { surface: Surface::Cone { frame, radius, half_angle }, borders: vec![sides] }]
        }
        "spline" => vec![Piece::whole(net(case))?],
        "oval" => {
            let oval = case.list("oval");
            let (x, y) = if oval[2] >= oval[3] { (Vec3::X, Vec3::Y) } else { (Vec3::Y, -Vec3::X) };
            let frame = Frame { origin: v(oval[0], oval[1], 0.0), x, y, z: Vec3::Z };
            let curve = Curve::Ellipse { frame, major: oval[2].max(oval[3]), minor: oval[2].min(oval[3]) };
            let side = Segment { curve, start: 0.0, end: TAU };
            vec![Piece::outlined(Surface::Spline(net(case).into()), &[side], &[])?]
        }
        "ring" => {
            let [outer, inner] = ["outer", "inner"].map(|name| rounded(&case.list(name)));
            vec![Piece::outlined(Surface::Plane { frame: Frame::WORLD }, &outer, &[inner])?]
        }
        "zone" => {
            let [low, high] = case.two("latitude").map(f64::to_radians);
            return turned(arc(0.0, 0.0, case.number("radius"), low, high), case.number("angle"));
        }
        "cylinder" => {
            let r = case.number("radius");
            return turned(line(v(r, 0.0, 0.0), v(r, case.number("height"), 0.0)), case.number("angle"));
        }
        other => panic!("no sheet {other}"),
    };
    let mut shapes = Shapes::default();
    let mut made = stitch_pieces(&mut shapes, &pieces, 1e-6, false)?.bodies;
    assert_eq!(made.len(), 1);
    Ok((shapes, made.swap_remove(0)))
}

/// The box from the exact faces, not from the triangles.
fn measured(shapes: &Shapes, body: &Body) -> Result<Ours> {
    let (mut ours, parts) = (ours::body(shapes, body)?, topology(shapes, body)?);
    let mut all: Option<Bounds> = None;
    for face in 0..parts.faces.len() {
        let one = Patch::new(shapes, &body.mesh, &parts, face)?.bounds(&Matrix::IDENTITY)?;
        let least = |a: Vec3, b: Vec3| v(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
        all = Some(all.map_or(one, |all| Bounds { min: least(all.min, one.min), max: -least(-all.max, -one.max) }));
    }
    let all = all.ok_or_else(|| Error::broken("a body without faces"))?;
    for (name, value) in &mut ours.values {
        if name == "box" {
            *value = vec![all.min.x, all.min.y, all.min.z, all.max.x, all.max.y, all.max.z];
        }
    }
    Ok(ours)
}

#[test]
fn thicken_faults() {
    compare("thicken-faults", |case| {
        let (mut shapes, sheet) = sheet(case)?;
        let body = thicken(&mut shapes, &sheet, case.number("thickness"), case.number("symmetric") == 1.0)?;
        measured(&shapes, &body)
    });
}
