// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners in which three or more roundings meet, against OpenCascade, OpenSCAD and the formulas: the cases of
//! `kernel/cases/judged/roundings-corners_balls.txt`, made by `kernel/cases/judges/ops/roundings-corners_balls.py`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[allow(dead_code)]
#[path = "edges/parts.rs"]
mod parts;

use body::Shapes;
use body::measure::Patch;
use feature::{Axis, moved, sew, sphere_part, turn};
use geom::Frame;
use judged::{Case, Ours, compare};
use num::{Fault, Matrix, Result, Vec3};
use parts::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// What `ours::body` says, but with the box around the exact faces. That around the facets of a ball can be 0.002 mm too
/// small, and the judges allow 0.001 mm.
fn measured(part: &Part) -> Result<Ours> {
    let mut ours = ours::body(&part.shapes, &part.body)?;
    let least = |a: Vec3, b: Vec3| v(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
    let (mut low, mut high) = (v(f64::MAX, f64::MAX, f64::MAX), v(f64::MIN, f64::MIN, f64::MIN));
    for face in 0..part.topology.faces.len() {
        let one = Patch::new(&part.shapes, &part.body.mesh, &part.topology, face)?.bounds(&Matrix::IDENTITY)?;
        (low, high) = (least(low, one.min), -least(-high, -one.max));
    }
    for (name, value) in &mut ours.values {
        if name == "box" {
            *value = vec![low.x, low.y, low.z, high.x, high.y, high.z];
        }
    }
    Ok(ours)
}

/// Round all edges of the case's radius; a case with an axis is turned first.
fn all_round(case: &Case, mut part: Part) -> Result<Ours> {
    if case.name.ends_with("turned") {
        let [x, y, z] = case.three("axis");
        let axis = v(x, y, z);
        let axis = Axis { origin: Vec3::ZERO, direction: axis * (1.0 / axis.length()) };
        let body = moved(&mut part.shapes, &part.body, &turn(&axis, case.number("angle").to_radians())?)?;
        part = Part::new(part.shapes, body);
    }
    let edges = part.edges(|_| true);
    let done = part.round_all(&[(edges, case.number("r"))])?;
    measured(&done)
}

/// A body between the flat faces through the points of the case.
fn flat(case: &Case) -> Result<Part> {
    let points: Vec<Vec3> = case.rows("points").iter().map(|p| v(p[0], p[1], p[2])).collect();
    let faces: Vec<Vec<Vec<Vec3>>> =
        case.rows("faces").iter().map(|face| vec![face.iter().map(|&k| points[k as usize]).collect()]).collect();
    let mut shapes = Shapes::default();
    let body = sew(&mut shapes, &faces)?;
    Ok(Part::new(shapes, body))
}

fn quarter(radius: f64) -> sketch::Border {
    outline(vec![
        line(Vec3::ZERO, v(radius, 0.0, 0.0)),
        arc(0.0, 0.0, radius, 0.0, FRAC_PI_2),
        line(v(0.0, radius, 0.0), Vec3::ZERO),
    ])
}

/// A block with half a disc bitten out of one side.
fn bite() -> Part {
    let border = outline(vec![
        line(v(-15.0, 0.0, 0.0), v(15.0, 0.0, 0.0)),
        line(v(15.0, 0.0, 0.0), v(15.0, 20.0, 0.0)),
        line(v(15.0, 20.0, 0.0), v(6.0, 20.0, 0.0)),
        arc(0.0, 20.0, 6.0, PI, 2.0 * PI).reversed(),
        line(v(-6.0, 20.0, 0.0), v(-15.0, 20.0, 0.0)),
        line(v(-15.0, 20.0, 0.0), v(-15.0, 0.0, 0.0)),
    ]);
    Part::prism(&[border], 0.0, 12.0)
}

/// The floor and the upright edges of a half round pocket.
fn pocket(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(40.0, 40.0)], -10.0, 5.0);
    let tool = prism(&mut shapes, &[half(10.0)], 0.0, 8.0);
    let body = body::cut(&shapes, &plate, &[&tool])?;
    let mut part = Part::new(shapes, body);
    let edges = part.edges(|p| p.x.hypot(p.y) < 11.0 && p.z < 4.0);
    assert_eq!(edges.len(), 4, "{}", case.name);
    let done = part.round_all(&[(edges, case.number("r"))])?;
    measured(&done)
}

/// The upright edge at (10, 0), the line and the arc of the top of half a cylinder.
fn one_corner(case: &Case) -> Result<Ours> {
    let mut part = Part::prism(&[half(10.0)], 0.0, 12.0);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let edges = part.edges(|p| near(p.z, 12.0) || (near(p.x, 10.0) && near(p.y, 0.0)));
    assert_eq!(edges.len(), 3, "{}", case.name);
    let done = part.round_all(&[(edges, case.number("r"))])?;
    measured(&done)
}

/// A pin in the inner corner of two walls and a floor: its foot, the foot of the walls and where it meets them.
fn pin(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let slab = |shapes: &mut Shapes, x: f64, y: f64, z: f64| {
        prism(shapes, &[polygon(&[(0.0, 0.0), (x, 0.0), (x, y), (0.0, y)])], 0.0, z)
    };
    let floor = slab(&mut shapes, 30.0, 30.0, 5.0);
    let one = slab(&mut shapes, 30.0, 4.0, 15.0);
    let other = slab(&mut shapes, 4.0, 30.0, 15.0);
    let post = prism(&mut shapes, &[circle(6.0, 6.0, 3.0)], 0.0, 12.0);
    let body = body::join(&shapes, &[&floor, &one, &other, &post])?;
    let mut part = Part::new(shapes, body);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let edges = part.edges(|p| {
        let foot = near(p.z, 5.0) && p.x > 3.9 && p.y > 3.9 && p.x < 29.9 && p.y < 29.9;
        let beside = near(p.x, 4.0) && p.y > 4.0 && p.y < 9.0 || near(p.y, 4.0) && p.x > 4.0 && p.x < 9.0;
        foot || p.z > 5.1 && p.z < 12.0 && beside
    });
    assert_eq!(edges.len(), 5, "{}", case.name);
    let done = part.round_all(&[(edges, case.number("r"))])?;
    measured(&done)
}

fn balls(case: &Case) -> Result<Ours> {
    let name = case.name.as_str();
    match name.split('_').nth(1).unwrap_or("") {
        "block" | "thin" | "triangle" | "tetrahedron" | "pyramid" | "skew" => all_round(case, flat(case)?),
        "half" => all_round(case, Part::prism(&[half(10.0)], 0.0, 12.0)),
        "quarter" => all_round(case, Part::prism(&[quarter(10.0)], 0.0, 12.0)),
        "bite" => all_round(case, bite()),
        "pocket" => pocket(case),
        "pin" => pin(case),
        "one" => one_corner(case),
        "refused" => match name {
            "ball_refused_room" => all_round(case, Part::prism(&[rectangle(20.0, 14.0)], 0.0, 6.0)),
            _ => all_round(case, Part::prism(&[half(10.0)], 0.0, 12.0)),
        },
        _ => panic!("a case that this test does not know: {name}"),
    }
}

#[test]
fn roundings_corners_balls() {
    compare("roundings-corners_balls", balls);
}

/// Three roundings of different radii in a corner beside a round face are not written; the error says so.
#[test]
fn different_radii_beside_a_round_face() {
    let mut part = Part::prism(&[half(10.0)], 0.0, 12.0);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let top = part.edges(|p| near(p.z, 12.0));
    let upright = part.edges(|p| near(p.x, 10.0) && near(p.y, 0.0));
    let error = part.round_all(&[(top, 2.0), (upright, 1.0)]).err().expect("is refused");
    assert_eq!(error.fault, Fault::Missing, "{error:?}");
}

/// The rim of half a ball of radius 10, by the integral over the height. This is not written yet, and the error says so;
/// whoever writes it has to get this volume.
#[test]
fn a_rim_beside_a_ball() {
    let mut shapes = Shapes::default();
    let body = sphere_part(&mut shapes, &Frame::WORLD, 10.0, [0.0, 10.0], TAU).expect("half a ball");
    let mut part = Part::new(shapes, body);
    let rim = part.edges(|_| true);
    let (big, r) = (10.0f64, 2.0f64);
    let far = ((big - r).powi(2) - r * r).sqrt();
    let low = big * r / (big - r);
    let below = sum(0.0, low, |z| PI * (far + (r * r - (r - z).powi(2)).max(0.0).sqrt()).powi(2));
    let above = PI * (big * big * (big - low) - (big.powi(3) - low.powi(3)) / 3.0);
    match part.try_round(rim, r) {
        Ok(done) => assert!((done.volume() - below - above).abs() < 0.01),
        Err(error) => assert_eq!(error.fault, Fault::Missing, "{error:?}"),
    }
}

/// Half a cylinder with a leaning top: an edge of the top is a part of an ellipse and ends in corners of three. The ball
/// does not come to rest there yet, and the error says so.
#[test]
fn a_corner_at_an_ellipse() {
    let part = Part::prism(&[half(10.0)], 0.0, 20.0);
    let mut shapes = part.shapes.clone();
    let place = Frame::around(v(0.0, 0.0, 12.0), v(-0.25, 0.0, 1.0)).expect("a direction");
    let block = placed(&mut shapes, place, &[rectangle(200.0, 200.0)], 0.0, 100.0);
    let body = body::cut(&shapes, &part.body, &[&block]).expect("a body");
    let mut part = Part::new(shapes, body);
    let (whole, all) = (part.volume(), part.edges(|_| true));
    match part.try_round(all, 1.5) {
        Ok(done) => assert!(done.volume() < whole),
        Err(error) => assert_eq!(error.fault, Fault::Missing, "{error:?}"),
    }
}
