// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Walls whose faces vanish, round walls, slanted borders and sheets that go on up to a face, against OpenCascade and
//! OpenSCAD: the cases `walls_*` of `kernel/cases/judged`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[path = "edges/parts.rs"]
#[allow(dead_code)]
mod parts;

use body::measure::{Bounds, Patch, Tree};
use body::{Body, Shapes, join};
use feature::{Axis, Beyond, Corners, End, OwnWall, Revolve, Shell, sew};
use geom::{Curve, Frame, Segment, Spline, Surface};
use judged::{Case, Ours, compare};
use num::{Error, Matrix, Result, Vec3};
use parts::{Part, arc, circle, line, outline, polygon, rectangle, v};
use std::f64::consts::{PI, TAU};

fn vector(row: &[f64]) -> Vec3 {
    v(row[0], row[1], row[2])
}

/// The curve that hangs between four corners.
fn bow(corners: &[Vec<f64>]) -> Segment {
    let points = corners.iter().map(|p| v(p[0], p[1], 0.0)).collect();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
    Segment { curve: Curve::Spline(spline.into()), start: 0.0, end: 1.0 }
}

/// The body from which a case starts: the same words as in `judges/ops/walls_*.py`.
fn start(case: &Case) -> Result<Part> {
    let mut shapes = Shapes::default();
    let quarter = |r: f64| {
        let (o, x, y) = (v(0.0, 0.0, 0.0), v(r, 0.0, 0.0), v(0.0, r, 0.0));
        outline(vec![line(o, x), arc(0.0, 0.0, r, 0.0, PI / 2.0), line(y, o)])
    };
    // Something that stands on a plate, whose middle is that of the plate
    let with = |plate: [f64; 3], border, high: f64| {
        let mut part = Part::prism(&[rectangle(plate[0], plate[1])], 0.0, plate[2]);
        let other = parts::prism(&mut part.shapes, &[border], plate[2] / 2.0, plate[2] + high);
        let body = join(&part.shapes, &[&part.body, &other])?;
        Ok::<Part, Error>(Part::new(part.shapes, body))
    };
    Ok(match case.word("kind") {
        "box" => {
            let [x, y, z] = case.three("size");
            Part::prism(&[rectangle(x, y)], 0.0, z)
        }
        "prism" => {
            let corners: Vec<(f64, f64)> = case.rows("outline").iter().map(|p| (p[0], p[1])).collect();
            Part::prism(&[polygon(&corners)], 0.0, case.number("h"))
        }
        "flat" | "fold" => {
            let corners: Vec<Vec3> = case.rows("corners").iter().map(|row| vector(row)).collect();
            let face = |side: &Vec<f64>| vec![side.iter().map(|i| corners[*i as usize]).collect::<Vec<Vec3>>()];
            let faces: Vec<_> = case.rows("sides").iter().map(face).collect();
            let body = sew(&mut shapes, &faces)?;
            Part::new(shapes, body)
        }
        "cylinder" => Part::prism(&[circle(0.0, 0.0, case.number("r"))], 0.0, case.number("h")),
        "bevelled_rod" => {
            let h = case.number("h");
            let mut rod = Part::prism(&[circle(0.0, 0.0, case.number("r"))], 0.0, h);
            let rims = rod.edges(|p| p.z == 0.0 || p.z == h);
            rod.bevel(rims, case.number("bevel"))
        }
        "cone" => {
            let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
            let (low, high) = (end(0.0, case.number("r")), end(case.number("h"), case.number("top")));
            let body = feature::cone(&mut shapes, low, high)?;
            Part::new(shapes, body)
        }
        "ribbed" => {
            let [wide, long, high] = case.three("rib");
            with(case.three("plate"), rectangle(wide, long), high)?
        }
        "pin" => {
            let pin = case.list("pin");
            with(case.three("plate"), circle(pin[0], pin[1], pin[2]), pin[3])?
        }
        "bowl" => {
            let r = case.number("r");
            let border = outline(vec![
                line(v(0.0, 0.0, 0.0), v(0.0, -r, 0.0)),
                arc(0.0, 0.0, r, -PI / 2.0, 0.0),
                line(v(r, 0.0, 0.0), v(0.0, 0.0, 0.0)),
            ]);
            let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: v(0.0, -1.0, 0.0) };
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            let step = Revolve { place, borders: &[border], axis, start: 0.0, end: TAU, solid: true };
            let body = feature::revolve(&mut shapes, &step)?;
            Part::new(shapes, body)
        }
        "quarter" => Part::prism(&[quarter(case.number("r"))], 0.0, case.number("h")),
        "pipe" => {
            // Around the y axis: x stays, the second axis of the outline is z, so the prism goes towards -y
            let (r, wide, slope) =
                (case.number("r"), case.number("wide"), 1.0 / case.number("slant").to_radians().tan());
            let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
            let rod = parts::placed(&mut shapes, place, &[quarter(r)], -wide, 0.0);
            // What lies before the plane y = slope * x goes away
            let far = 2.0 * r;
            let wedge = polygon(&[
                (-far, -far * slope),
                (-far, -far * slope - 1.0),
                (far, -far * slope - 1.0),
                (far, far * slope),
            ]);
            let knife = parts::prism(&mut shapes, &[wedge], -far, far);
            let body = body::cut(&shapes, &rod, &[&knife])?;
            Part::new(shapes, body)
        }
        "wave" => {
            let corners = case.rows("bow");
            let at = |p: &[f64]| v(p[0], p[1], 0.0);
            let (first, last) = (at(&corners[0]), at(&corners[3]));
            let (left, right) = (v(first.x, 0.0, 0.0), v(last.x, 0.0, 0.0));
            let back = bow(&corners.iter().rev().cloned().collect::<Vec<_>>());
            let sides = vec![line(left, right), line(right, last), back, line(first, left)];
            Part::prism(&[outline(sides)], 0.0, case.number("h"))
        }
        kind => return Err(Error::argument(format!("no body is called {kind}"))),
    })
}

/// The places that a parameter names; none when its list is empty.
fn places(case: &Case, name: &str) -> Vec<Vec3> {
    case.rows(name).iter().filter(|row| row.len() == 3).map(|row| vector(row)).collect()
}

fn faces(places: &[Vec3], part: &Part) -> Result<Vec<u32>> {
    let tree = Tree::new(&part.body.mesh)?;
    let face = |place: &Vec3| {
        let nearest = tree.nearest(*place);
        assert!(nearest.distance < 0.5, "nothing is at {place:?}");
        let at = |face: &body::Face| face.triangles.contains(&nearest.triangle);
        part.topology.faces.iter().position(at).expect("each triangle has a face") as u32
    };
    Ok(places.iter().map(face).collect())
}

/// What `ours::body` says, but with the box around the exact faces instead of that around the triangles.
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

fn walls(case: &Case, corners: Corners) -> Result<Ours> {
    let mut part = start(case)?;
    let open = faces(&places(case, "open"), &part)?;
    let (inside, outside) = (case.number("inside"), case.number("outside"));
    let mut others = Vec::new();
    if case.name == "own_side" {
        let face = faces(&places(case, "own_at"), &part)?[0];
        others.push(OwnWall { face, inside: case.number("own_wall"), outside });
    }
    let step = Shell { open: &open, inside, outside, others: &others, corners };
    let body = feature::shell(&mut part.shapes, &part.body, &part.topology, &step)?;
    measured(&part.shapes, &body)
}

#[test]
fn vanish() {
    compare("walls_vanish", |case| walls(case, Corners::Sharp));
}

#[test]
fn round() {
    compare("walls_round", |case| walls(case, Corners::Round));
}

#[test]
fn slant() {
    compare("walls_slant", |case| {
        let mut part = start(case)?;
        let at = match case.word("kind") {
            "fold" => return offset(&mut part, &[0, 1], case.number("by")),
            "flat" => return offset(&mut part, &[0, 1], case.number("by")),
            _ => [v(0.0, 30.0, 10.0), v(0.6 * case.number("r"), 40.0, 0.8 * case.number("r"))],
        };
        let faces = faces(&at, &part)?;
        offset(&mut part, &faces, case.number("by"))
    });
}

fn offset(part: &mut Part, faces: &[u32], by: f64) -> Result<Ours> {
    let body = feature::offset(&mut part.shapes, &part.body, &part.topology, faces, by)?;
    measured(&part.shapes, &body)
}

/// The surface up to which a case goes.
fn target(case: &Case) -> Surface {
    let at = v(case.three("at")[0], case.three("at")[1], case.three("at")[2]);
    let frame = |axis: [f64; 3]| {
        let axis = v(axis[0], axis[1], axis[2]);
        let aside = if axis.x.abs() < 0.9 * axis.length() { Vec3::X } else { Vec3::Y };
        Frame::new(at, axis, aside).expect("a frame")
    };
    match case.word("to") {
        "plane" => Surface::Plane { frame: frame(case.three("normal")) },
        "cylinder" => Surface::Cylinder { frame: frame(case.three("axis")), radius: case.number("radius") },
        "ball" => Surface::Sphere { frame: frame([0.0, 0.0, 1.0]), radius: case.number("radius") },
        other => panic!("no target is called {other}"),
    }
}

#[test]
fn reach() {
    compare("walls_reach", |case| {
        let mut solid = start(case)?;
        let faces = faces(&places(case, "faces"), &solid)?;
        let sheet = feature::offset(&mut solid.shapes, &solid.body, &solid.topology, &faces, 0.0)?;
        let mut part = Part::new(solid.shapes, sheet);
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
        let to = target(case);
        let body = feature::extend_to(&mut part.shapes, &part.body, &part.topology, &edges, &to, beyond)?;
        measured(&part.shapes, &body)
    });
}
