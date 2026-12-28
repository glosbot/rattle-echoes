// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Shell, offset, thicken and extend against OpenCascade and OpenSCAD: the cases `shell*` of `kernel/cases/judged`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[path = "edges/parts.rs"]
#[allow(dead_code)]
mod parts;

use body::measure::{Bounds, Patch, Tree};
use body::{Body, Shapes};
use feature::{Axis, Beyond, End, OwnWall, Revolve, Shell};
use geom::{Curve, Frame, Segment, Spline};
use judged::{Case, Ours, compare};
use num::{Error, Matrix, Result, Vec3};
use parts::{Part, arc, circle, line, outline, polygon, rectangle, v};
use sketch::Border;
use std::f64::consts::{PI, TAU};

/// The curve that hangs between four corners.
fn bow(corners: &[Vec<f64>]) -> Segment {
    let points = corners.iter().map(|p| v(p[0], p[1], 0.0)).collect();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
    Segment { curve: Curve::Spline(spline.into()), start: 0.0, end: 1.0 }
}

/// An outline with x as the distance from the z axis and y as the height, turned around it.
fn turned(border: Border, axis: f64, angle: f64) -> Result<Part> {
    let mut shapes = Shapes::default();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: v(0.0, -1.0, 0.0) };
    let axis = Axis { origin: v(axis, 0.0, 0.0), direction: Vec3::Z };
    let step = Revolve { place, borders: &[border], axis, start: 0.0, end: angle, solid: true };
    let body = feature::revolve(&mut shapes, &step)?;
    Ok(Part::new(shapes, body))
}

/// The solid from which a case starts: the same words as in `judges/ops/shell.py`.
fn solid(case: &Case) -> Result<Part> {
    let block = || {
        let [x, y, z] = case.three("size");
        Part::prism(&[rectangle(x, y)], 0.0, z)
    };
    Ok(match case.word("kind") {
        "box" => block(),
        "soft_box" => {
            let [x, y, _] = case.three("size");
            let mut block = block();
            let upright = block.edges(|p| p.x.abs() == x / 2.0 && p.y.abs() == y / 2.0);
            block.round(upright, case.number("r"))
        }
        "all_soft_box" => {
            let mut block = block();
            let all = block.edges(|_| true);
            block.round(all, case.number("r"))
        }
        "round_edge" => {
            let [x, _, z] = case.three("size");
            let mut block = block();
            let edge = block.edges(|p| p.x == x / 2.0 && p.z == z);
            block.round(edge, case.number("r"))
        }
        "cylinder" => Part::prism(&[circle(0.0, 0.0, case.number("r"))], 0.0, case.number("h")),
        "cone" => {
            let mut shapes = Shapes::default();
            let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
            let (low, high) = (end(0.0, case.number("r")), end(case.number("h"), case.number("top")));
            let body = feature::cone(&mut shapes, low, high)?;
            Part::new(shapes, body)
        }
        "bowl" => {
            let r = case.number("r");
            let border = vec![line(v(0.0, 0.0, 0.0), v(0.0, -r, 0.0)), arc(0.0, 0.0, r, -PI / 2.0, 0.0)];
            let lid = line(v(r, 0.0, 0.0), v(0.0, 0.0, 0.0));
            turned(outline(border.into_iter().chain([lid]).collect()), 0.0, TAU)?
        }
        "bend" => turned(circle(case.number("ring"), 0.0, case.number("r")), 0.0, PI)?,
        "wave" => {
            let corners = case.rows("bow");
            let at = |p: &[f64]| v(p[0], p[1], 0.0);
            let (first, last) = (at(&corners[0]), at(&corners[3]));
            let (left, right) = (v(first.x, 0.0, 0.0), v(last.x, 0.0, 0.0));
            // Counter-clockwise, so against the way of the bow
            let sides = vec![line(left, right), line(right, last), reversed(&corners), line(first, left)];
            Part::prism(&[outline(sides)], 0.0, case.number("h"))
        }
        "leaf" => {
            let low = case.rows("bow");
            let high: Vec<Vec<f64>> = low.iter().map(|p| vec![p[0], -p[1]]).collect();
            Part::prism(&[outline(vec![bow(&low), reversed(&high)])], 0.0, case.number("h"))
        }
        "steps" => {
            let [x, y, end] = case.three("way");
            let corners = [(0.0, -20.0), (end, -20.0), (end, y), (x, y), (x, 0.0), (0.0, 0.0)];
            Part::prism(&[polygon(&corners)], 0.0, case.number("h"))
        }
        "quarter" => {
            let r = case.number("r");
            let sides = vec![
                line(v(0.0, 0.0, 0.0), v(r, 0.0, 0.0)),
                arc(0.0, 0.0, r, 0.0, PI / 2.0),
                line(v(0.0, r, 0.0), v(0.0, 0.0, 0.0)),
            ];
            Part::prism(&[outline(sides)], 0.0, case.number("h"))
        }
        kind => return Err(Error::argument(format!("no solid is called {kind}"))),
    })
}

/// The bow from its last corner to its first one.
fn reversed(corners: &[Vec<f64>]) -> Segment {
    bow(&corners.iter().rev().cloned().collect::<Vec<_>>())
}

/// The places that a parameter names; none when its list is empty.
fn places(case: &Case, name: &str) -> Vec<Vec3> {
    case.rows(name).iter().filter(|row| row.len() == 3).map(|row| v(row[0], row[1], row[2])).collect()
}

fn faces(case: &Case, name: &str, part: &Part) -> Result<Vec<u32>> {
    let tree = Tree::new(&part.body.mesh)?;
    let face = |place: Vec3| {
        let nearest = tree.nearest(place);
        assert!(nearest.distance < 0.003, "nothing is at {place:?}");
        let at = |face: &body::Face| face.triangles.contains(&nearest.triangle);
        part.topology.faces.iter().position(at).expect("each triangle has a face") as u32
    };
    Ok(places(case, name).into_iter().map(face).collect())
}

/// The faces that a case names, as a sheet, moved by `distance`.
fn sheet(case: &Case, distance: f64) -> Result<(Shapes, Body)> {
    let mut part = solid(case)?;
    let faces = faces(case, "faces", &part)?;
    let body = feature::offset(&mut part.shapes, &part.body, &part.topology, &faces, distance)?;
    Ok((part.shapes, body))
}

/// What `ours::body` says, but with the box around the exact faces. That around the facets of a ball can be 0.002 mm too
/// small, and the judges allow 0.001 mm.
fn measured(shapes: &Shapes, body: &Body) -> Result<Ours> {
    let (mut ours, topology) = (ours::body(shapes, body)?, body::topology(shapes, body)?);
    let mut all: Option<Bounds> = None;
    for face in 0..topology.faces.len() {
        let one = Patch::new(shapes, &body.mesh, &topology, face)?.bounds(&Matrix::IDENTITY)?;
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
fn shell() {
    compare("shell", |case| {
        let mut part = solid(case)?;
        let open = faces(case, "open", &part)?;
        let (inside, outside) = (case.number("inside"), case.number("outside"));
        let mut others = Vec::new();
        if case.name == "own_thickness" {
            let right = part.topology.faces.iter().position(|face| face.centre.x == case.three("size")[0] / 2.0);
            others.push(OwnWall { face: right.expect("a right side") as u32, inside: case.number("other"), outside });
        }
        let step = Shell { open: &open, inside, outside, others: &others, ..Shell::default() };
        let body = feature::shell(&mut part.shapes, &part.body, &part.topology, &step)?;
        measured(&part.shapes, &body)
    });
}

#[test]
fn offset() {
    compare("shell_offset", |case| {
        let (shapes, body) = sheet(case, case.number("by"))?;
        measured(&shapes, &body)
    });
}

#[test]
fn thicken() {
    compare("shell_thicken", |case| {
        let (mut shapes, sheet) = sheet(case, 0.0)?;
        let body = feature::thicken(&mut shapes, &sheet, case.number("by"), case.number("both") == 1.0)?;
        measured(&shapes, &body)
    });
}

#[test]
fn extend() {
    compare("shell_extend", |case| {
        let (shapes, sheet) = sheet(case, 0.0)?;
        let mut part = Part::new(shapes, sheet);
        let near = places(case, "edges");
        // A closed edge has no middle that one could name
        let on = |edge: &body::Edge| {
            let curve = &edge.curve;
            near.iter().any(|place| (curve.curve.point(curve.nearest(*place)) - *place).length() < 1e-5)
        };
        let all = part.topology.edges.iter().enumerate();
        let edges: Vec<u32> = all.filter(|(_, edge)| on(edge)).map(|(number, _)| number as u32).collect();
        assert_eq!(edges.len(), near.len());
        let beyond = if case.number("straight") == 1.0 { Beyond::Straight } else { Beyond::Surface };
        let by = case.number("by");
        let body = feature::extend(&mut part.shapes, &part.body, &part.topology, &edges, by, beyond)?;
        measured(&part.shapes, &body)
    });
}
