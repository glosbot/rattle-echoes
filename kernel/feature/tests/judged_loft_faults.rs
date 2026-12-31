// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lofts and turned bodies that were refused or slow, against OpenCascade and OpenSCAD: `kernel/cases/judged/loft-faults.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "judged_loft/measured.rs"]
mod measured;
#[path = "../../cases/ours.rs"]
mod ours;
#[path = "skin/shapes.rs"]
#[allow(dead_code)]
mod shapes;

use body::{Body, Shapes};
use feature::{Axis, Loft, LoftWays, Revolve, Section, loft, revolve, revolve_aslant};
use geom::{Curve, Frame, Segment, Spline};
use judged::{Case, compare};
use measured::measured;
use num::{Result, Vec3};
use shapes::*;
use sketch::Border;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// Upright, with x to the right and y up.
const WALL: Frame = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: Vec3::new(0.0, -1.0, 0.0) };

fn corners(case: &Case, name: &str) -> Vec<Vec3> {
    case.rows(name).iter().map(|row| v(row[0], row[1])).collect()
}

/// Two outlines at the heights 0 and h, and lines that join points of them.
fn between(shapes: &mut Shapes, case: &Case, outlines: [Border; 2], joined: &[Vec<Vec3>]) -> Result<Body> {
    let [low, high] = outlines;
    let sections = [(at(0.0), vec![low]), (at(case.number("h")), vec![high])];
    with(shapes, &sections, false, &LoftWays { joined, ruled: case.name == "five_arcs", ..LoftWays::default() })
}

/// The line between the same place of two outlines of which the upper one is turned.
fn turned_line(case: &Case, radius: f64) -> Vec<Vec3> {
    let (sin, cos) = case.number("turn").to_radians().sin_cos();
    vec![v(radius, 0.0), Vec3::new(radius * cos, radius * sin, case.number("h"))]
}

/// Arcs in a ring that curve inwards.
fn star(case: &Case, turn: f64) -> Border {
    let [count, out, inside] = ["count", "out", "inside"].map(|name| case.number(name));
    let half = out * (PI / count).sin();
    let deep = out * (PI / count).cos() - inside;
    let radius = (half * half + deep * deep) / (2.0 * deep);
    let open = (half / radius).asin();
    let bow = |i: usize| {
        let middle = (i as f64 + 0.5) / count * TAU + turn;
        let centre = v(middle.cos(), middle.sin()) * (inside + radius);
        arc(centre, radius, middle + PI + open, middle + PI - open)
    };
    border((0..count as usize).map(bow).collect())
}

/// A closed loft through squares that stand across a circle around the z axis, with the circle as its centre line.
fn ring(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let [half, radius, count, turn] = ["half", "radius", "count", "turn"].map(|name| case.number(name));
    let place = |i: usize| {
        let (sin, cos) = (i as f64 / count * TAU).sin_cos();
        let frame = Frame { origin: v(radius * cos, radius * sin), x: v(cos, sin), y: Vec3::Z, z: v(sin, -cos) };
        let corner = |k: usize| {
            let (sin, cos) = (PI / 4.0 + turn * PI / 2.0 * i as f64 / count + k as f64 * PI / 2.0).sin_cos();
            v(half * cos, half * sin)
        };
        (frame, vec![polygon(&[0, 1, 2, 3].map(corner))])
    };
    let places: Vec<_> = (0..count as usize).map(place).collect();
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let line = [arc(Vec3::ZERO, radius, 0.0, TAU)];
    loft(shapes, &Loft { sections: &sections, rails: &[], centre_line: Some(&line), closed: true, solid: true })
}

/// The curve with four control points, all of whose weights are 1.
fn bow(points: &[Vec3]) -> Segment {
    if let [from, to] = points {
        return line(*from, *to);
    }
    let knots = [[0.0; 4], [1.0; 4]].concat();
    let spline = Spline { degree: 3, knots, points: points.to_vec(), weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

/// An outline in a plane beside the z axis, turned around it.
fn around(shapes: &mut Shapes, case: &Case, outline: Border, beside: f64, solid: bool) -> Result<Body> {
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let end = case.number("angle").to_radians();
    let borders = [outline];
    let step =
        Revolve { place: Frame { origin: Vec3::Y * beside, ..WALL }, borders: &borders, axis, start: 0.0, end, solid };
    if beside == 0.0 { revolve(shapes, &step) } else { revolve_aslant(shapes, &step) }
}

#[test]
fn loft_faults() {
    compare("loft-faults", |case| {
        let mut shapes = Shapes::default();
        let number = |name: &str| case.number(name);
        let body = match case.name.as_str() {
            "rounded_tight" | "rounded_large" | "rounded_flat" => {
                let half = number("side") / 2.0;
                let low = rounded(v(-half, -half), v(half, half), number("round"));
                between(&mut shapes, case, [low, circle(Vec3::ZERO, number("r"))], &[])
            }
            "named_start" => {
                let low = circle(Vec3::ZERO, number("r"));
                between(&mut shapes, case, [low.clone(), low], &[turned_line(case, number("r"))])
            }
            "five_arcs" => {
                let outlines = [star(case, 0.0), star(case, number("turn").to_radians())];
                between(&mut shapes, case, outlines, &[turned_line(case, number("out"))])
            }
            "five_corners" => between(&mut shapes, case, ["a", "b"].map(|name| polygon(&corners(case, name))), &[]),
            "ring_half" | "ring_quarter" => ring(&mut shapes, case),
            "beside_line" | "beside_ring" | "beside_slanted" => {
                let (points, solid) = (corners(case, "outline"), number("solid") == 1.0);
                let outline = if solid { polygon(&points) } else { border(vec![line(points[0], points[1])]) };
                around(&mut shapes, case, outline, number("aside"), solid)
            }
            "vessel" => {
                let points = |row: Vec<f64>| row.chunks(2).map(|p| v(p[0], p[1])).collect::<Vec<Vec3>>();
                let pieces = case.rows("pieces").into_iter().map(|row| bow(&points(row))).collect();
                around(&mut shapes, case, border(pieces), 0.0, true)
            }
            other => unreachable!("{other} is not written here"),
        }?;
        if body.solid { measured(&shapes, &body) } else { ours::body(&shapes, &body) }
    });
}
