// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Changed faces against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged/faces.txt`. Each body is built from
//! its steps `before` and then changed. The judges have built the final form directly, or taken the faces away themselves.
//! `judges/ops/faces.py` says what the words of a step mean.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::measure::{Thing, Tree, apart};
use body::{Body, Shapes, Topology, cut, intersect, join, topology};
use feature::{
    Axis, Bevel, BevelSize, End, Extrude, Radius, Rounding, Target, chamfer, cone, cuboid, delete_face, extrude,
    fillet, move_face, moved, offset_face, open_face, replace_face, round_face, sphere, torus, turn,
};
use geom::{Curve, Frame, Segment, Spline, Surface};
use judged::{Case, Ours, compare};
use num::{Matrix, Result, Vec3};
use sketch::Border;
use std::sync::Arc;

type Row = Vec<String>;

/// The rows of a parameter as words; `Case` only gives numbers. None when the case does not have it.
fn words(text: &str, case: &Case, name: &str) -> Vec<Row> {
    let begin = format!("case {}", case.name);
    let own = text.lines().skip_while(|line| **line != begin).skip(1).take_while(|line| *line != "end");
    let all = own.map(|line| line.split_whitespace().collect::<Vec<_>>());
    let rows = all.filter(|w| w.len() > 1 && w[0] == "param" && w[1] == name);
    rows.map(|w| w[2..].iter().map(|x| x.to_string()).collect()).collect()
}

fn numbers(row: &[String]) -> Vec<f64> {
    row.iter().map(|w| w.parse().unwrap_or_else(|_| panic!("{w} is no number"))).collect()
}

fn vec(n: &[f64]) -> Vec3 {
    Vec3::new(n[0], n[1], n[2])
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let along = b - a;
    Segment { curve: Curve::Line { origin: a, direction: along.unit().unwrap() }, start: 0.0, end: along.length() }
}

fn lines(points: &[Vec3], closed: bool) -> Border {
    let count = points.len() - usize::from(!closed);
    (0..count).map(|i| (i as u32, line(points[i], points[(i + 1) % points.len()]))).collect()
}

/// The plane of xz, raised along y from `start`.
fn upright(start: f64) -> Frame {
    // x and z of the drawing are x and z of the body, so the normal is -y
    Frame { origin: Vec3::new(0.0, start, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

fn solid(shapes: &mut Shapes, kind: &str, n: &[f64]) -> Result<Body> {
    match kind {
        "box" => {
            let size = vec(&n[3..]);
            cuboid(shapes, &Frame { origin: vec(n) + size * 0.5, ..Frame::WORLD }, size)
        }
        "pin" => {
            let up = vec(&n[3..]).unit().unwrap();
            let bottom = End { centre: vec(n), radius: n[6] };
            cone(shapes, bottom, End { centre: vec(n) + up * n[8], radius: n[7] })
        }
        "ball" => sphere(shapes, vec(n), n[3]),
        "ring" => torus(shapes, &Axis { origin: vec(n), direction: vec(&n[3..]).unit().unwrap() }, n[6], n[7]),
        "prism" => {
            let (x, y, z) = match n[0] as i32 {
                0 => (Vec3::Y, Vec3::Z, Vec3::X),
                1 => (Vec3::Z, Vec3::X, Vec3::Y),
                _ => (Vec3::X, Vec3::Y, Vec3::Z),
            };
            let points: Vec<Vec3> = n[3..].chunks(2).map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
            let place = Frame { origin: Vec3::ZERO, x, y, z };
            raised(shapes, place, lines(&points, true), n[1], n[1] + n[2], true)
        }
        "wave" => {
            assert!(n[2] == 0.0, "only the judges build the final form");
            let points: Vec<Vec3> = n[3..].chunks(2).map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
            let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
            let spline = Spline { degree: 3, knots, points: points.clone(), weights: Vec::new() };
            let top = Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 };
            let (a, b) = (points[0], points[3]);
            let feet = [Vec3::new(b.x, 0.0, 0.0), Vec3::new(a.x, 0.0, 0.0)];
            let border = vec![(0, top), (1, line(b, feet[0])), (2, line(feet[0], feet[1])), (3, line(feet[1], a))];
            raised(shapes, upright(0.0), border, -n[0], -n[0] - n[1], true)
        }
        _ => panic!("an unknown solid: {kind}"),
    }
}

fn raised(shapes: &mut Shapes, place: Frame, border: Border, start: f64, end: f64, solid: bool) -> Result<Body> {
    // The outer border runs counter-clockwise
    let area: f64 =
        border.iter().map(|(_, s)| (s.start_point(), s.end_point())).map(|(a, b)| a.x * b.y - a.y * b.x).sum();
    let border = if solid && area < 0.0 {
        border.iter().rev().enumerate().map(|(i, (_, s))| (i as u32, s.reversed())).collect()
    } else {
        border
    };
    extrude(shapes, &Extrude { place, borders: &[border], start, end, taper: [0.0; 2], solid })
}

/// The number of the thing next to each place.
fn next_to(shapes: &Shapes, body: &Body, parts: &Topology, places: &[Vec<f64>], faces: bool) -> Result<Vec<u32>> {
    let tree = Tree::new(&body.mesh)?;
    let whole = Thing::Body { shapes, mesh: &body.mesh, topology: parts, tree: &tree };
    let near = apart(&whole, &Thing::Point(vec(&places[0])), &Matrix::IDENTITY)?;
    assert!(near.distance < 0.5, "{places:?}: the first place lies {} mm beside the body", near.distance);
    let count = if faces { parts.faces.len() } else { parts.edges.len() };
    let mut found = Vec::new();
    for p in places {
        let mut best = (f64::INFINITY, 0);
        for i in 0..count {
            let thing = if faces {
                Thing::Face { shapes, mesh: &body.mesh, topology: parts, face: i }
            } else {
                Thing::Edge(parts.edges[i].curve.clone())
            };
            let gap = apart(&thing, &Thing::Point(vec(p)), &Matrix::IDENTITY)?.distance;
            if gap < best.0 - 1e-9 {
                best = (gap, i as u32);
            }
        }
        found.push(best.1);
    }
    Ok(found)
}

fn build(shapes: &mut Shapes, steps: &[Row]) -> Result<Body> {
    let (kind, first) = (steps[0][1].as_str(), numbers(&steps[0][2..]));
    let mut body = solid(shapes, kind, &first)?;
    for step in &steps[1..] {
        let (verb, kind, n) = (step[0].as_str(), step[1].as_str(), numbers(&step[2..]));
        body = match verb {
            "turn" => {
                let axis = Axis { origin: vec(&n), direction: vec(&n[3..]).unit().unwrap() };
                moved(shapes, &body, &turn(&axis, n[6].to_radians())?)?
            }
            "round" | "bevel" => {
                let parts = topology(shapes, &body)?;
                let places: Vec<Vec<f64>> = n[1..].chunks(3).map(<[f64]>::to_vec).collect();
                let edges = next_to(shapes, &body, &parts, &places, false)?;
                if verb == "round" {
                    let rounding = Rounding { edges, radius: Radius::Constant(n[0]), smooth: false };
                    fillet(shapes, &body, &parts, &[rounding], true)?
                } else {
                    chamfer(shapes, &body, &parts, &[Bevel { edges, size: BevelSize::Equal(n[0]) }])?
                }
            }
            _ => {
                let other = solid(shapes, kind, &n)?;
                match verb {
                    "add" => join(shapes, &[&body, &other])?,
                    "cut" => cut(shapes, &body, &[&other])?,
                    "common" => intersect(shapes, &body, &other)?,
                    _ => panic!("an unknown step: {verb}"),
                }
            }
        };
    }
    Ok(body)
}

/// All faces but the planes across an axis, and but those next to the places in `keep`.
fn round_ones(shapes: &Shapes, body: &Body, parts: &Topology, keep: &[Row]) -> Result<Vec<u32>> {
    let keep: Vec<Vec<f64>> = keep.iter().map(|row| numbers(row)).collect();
    let kept = if keep.is_empty() { Vec::new() } else { next_to(shapes, body, parts, &keep, true)? };
    let level = |face: u32| match &shapes.surfaces[parts.faces[face as usize].surface as usize] {
        Surface::Plane { frame } => [frame.z.x, frame.z.y, frame.z.z].iter().any(|x| x.abs() > 1.0 - 1e-9),
        _ => false,
    };
    Ok((0..parts.faces.len() as u32).filter(|face| !level(*face) && !kept.contains(face)).collect())
}

fn changed(text: &str, case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let shapes = &mut shapes;
    let body = build(shapes, &words(text, case, "before")).unwrap_or_else(|e| panic!("{}: before: {e}", case.name));
    let parts = topology(shapes, &body)?;
    let rows = words(text, case, "faces");
    let faces = if rows[0][0] == "round" {
        round_ones(shapes, &body, &parts, &words(text, case, "keep"))?
    } else {
        let places: Vec<Vec<f64>> = rows.iter().map(|row| numbers(row)).collect();
        next_to(shapes, &body, &parts, &places, true)?
    };
    let result = match case.word("edit") {
        "offset" => {
            let steps: Vec<(u32, f64)> = faces.iter().copied().zip(case.list("by")).collect();
            offset_face(shapes, &body, &parts, &steps)?
        }
        "radius" => round_face(shapes, &body, &parts, &faces, case.number("radius"))?,
        "move" => {
            let n = case.list("move");
            let turned = turn(&Axis { origin: vec(&n), direction: vec(&n[3..]).unit().unwrap() }, n[6].to_radians())?;
            let matrix = Matrix { origin: turned.origin + vec(&n[7..]), ..turned };
            move_face(shapes, &body, &parts, &faces, &matrix)?
        }
        "delete" => delete_face(shapes, &body, &parts, &faces)?,
        "open" => open_face(&body, &parts, &faces)?,
        "replace" => {
            let row = words(text, case, "target").swap_remove(0);
            let n = numbers(&row[1..]);
            match row[0].as_str() {
                "plane" => {
                    let frame = Frame::around(vec(&n), vec(&n[3..])).unwrap();
                    replace_face(shapes, &body, &parts, &faces, Target::Surface(&Surface::Plane { frame }))?
                }
                "ball" => {
                    let surface = Surface::Sphere { frame: Frame { origin: vec(&n), ..Frame::WORLD }, radius: n[3] };
                    replace_face(shapes, &body, &parts, &faces, Target::Surface(&surface))?
                }
                "pin" => {
                    let frame = Frame::around(vec(&n), vec(&n[3..])).unwrap();
                    let half_angle = ((n[7] - n[6]) / n[8]).atan();
                    let surface = if n[6] == n[7] {
                        Surface::Cylinder { frame, radius: n[6] }
                    } else {
                        Surface::Cone { frame, radius: n[6], half_angle }
                    };
                    replace_face(shapes, &body, &parts, &faces, Target::Surface(&surface))?
                }
                "face" => {
                    let other = next_to(shapes, &body, &parts, &[n], true)?[0];
                    let surface = shapes.surfaces[parts.faces[other as usize].surface as usize].clone();
                    replace_face(shapes, &body, &parts, &faces, Target::Surface(&surface))?
                }
                "sheet" => {
                    let points: Vec<Vec3> = n.chunks(2).map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
                    let sheet = raised(shapes, upright(0.0), lines(&points, false), 5.0, -45.0, false)?;
                    replace_face(shapes, &body, &parts, &faces, Target::Sheet(&sheet))?
                }
                other => panic!("an unknown target: {other}"),
            }
        }
        other => panic!("an unknown change: {other}"),
    };
    ours::body(shapes, &result)
}

#[test]
fn faces() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../cases/judged/faces.txt");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    compare("faces", |case| changed(&text, case));
}
