// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings wider than the faces beside their edge against OpenCascade, OpenSCAD and the formulas: the cases of
//! `kernel/cases/judged/roundings-wide.txt` and `roundings-wide_more.txt`, made by the files of the same names in
//! `kernel/cases/judges/ops`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, Topology, topology};
use feature::{
    Axis, Bevel, BevelSize, Extrude, Radius, Revolve, Rounding, chamfer, extrude, fillet, moved, revolve, turn,
};
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours, compare};
use num::{Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

fn polygon(corners: &[(f64, f64)]) -> Border {
    let at = |i: usize| v(corners[i % corners.len()].0, corners[i % corners.len()].1, 0.0);
    (0..corners.len()).map(|i| (i as u32, line(at(i), at(i + 1)))).collect()
}

fn circle(x: f64, y: f64, radius: f64) -> Border {
    let frame = Frame { origin: v(x, y, 0.0), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU })]
}

fn raised(shapes: &mut Shapes, place: Frame, border: Border, start: f64, end: f64) -> Result<Body> {
    extrude(shapes, &Extrude { place, borders: &[border], start, end, taper: [0.0; 2], solid: true })
}

fn cuboid(shapes: &mut Shapes, [x, y, z]: [f64; 3], [a, b, c]: [f64; 3]) -> Result<Body> {
    let border = polygon(&[(a, b), (a + x, b), (a + x, b + y), (a, b + y)]);
    raised(shapes, Frame::WORLD, border, c, c + z)
}

fn cylinder(shapes: &mut Shapes, [x, y]: [f64; 2], radius: f64, from: f64, to: f64) -> Result<Body> {
    raised(shapes, Frame::WORLD, circle(x, y, radius), from, to)
}

fn block(shapes: &mut Shapes) -> Result<Body> {
    cuboid(shapes, [40.0, 30.0, 20.0], [0.0; 3])
}

/// A floor of 5 with a wall of 5 along y = 0, up to z = 20.
fn ledge(shapes: &mut Shapes) -> Result<Body> {
    let floor = cuboid(shapes, [40.0, 30.0, 5.0], [0.0; 3])?;
    let wall = cuboid(shapes, [40.0, 5.0, 20.0], [0.0; 3])?;
    body::join(shapes, &[&floor, &wall])
}

/// The straight edges along x at these places (y, z), in the frame `back` of the case.
fn along_x(parts: &Topology, back: &Matrix, places: &[(f64, f64)]) -> Vec<u32> {
    let mut found = Vec::new();
    for (number, edge) in parts.edges.iter().enumerate() {
        let Segment { ref curve, start, end } = edge.curve;
        let ends = [start, (start + end) / 2.0, end].map(|t| back.point(curve.point(t)));
        if places.iter().any(|&(y, z)| ends.iter().all(|p| near(p.y, y) && near(p.z, z))) {
            found.push(number as u32);
        }
    }
    for &(y, z) in places {
        let any = found.iter().any(|&n| {
            let edge = &parts.edges[n as usize].curve;
            let p = back.point(edge.curve.point(edge.start));
            near(p.y, y) && near(p.z, z)
        });
        assert!(any, "no edge at y = {y}, z = {z}");
    }
    found
}

/// The circles and arcs of this radius about the z axis at this height.
fn rim(parts: &Topology, radius: f64, height: f64) -> Vec<u32> {
    let mut found = Vec::new();
    for (number, edge) in parts.edges.iter().enumerate() {
        let Segment { ref curve, start, end } = edge.curve;
        let spots = [0.0, 0.25, 0.5, 0.75, 1.0].map(|share| curve.point(start + (end - start) * share));
        if spots.iter().all(|p| (p.x.hypot(p.y) - radius).abs() < 1e-6 && near(p.z, height)) {
            found.push(number as u32);
        }
    }
    assert!(!found.is_empty(), "no rim of radius {radius} at {height}");
    found
}

fn round(shapes: &mut Shapes, body: &Body, edges: Vec<u32>, parts: &Topology, radius: f64) -> Result<Ours> {
    let rounding = Rounding { edges, radius: Radius::Constant(radius), smooth: false };
    let body = fillet(shapes, body, parts, &[rounding], true)?;
    ours::body(shapes, &body)
}

/// Rounds the straight edges along x at these places.
fn rounded_at(shapes: &mut Shapes, body: &Body, places: &[(f64, f64)], radius: f64) -> Result<Ours> {
    let parts = topology(shapes, body)?;
    let edges = along_x(&parts, &Matrix::IDENTITY, places);
    round(shapes, body, edges, &parts, radius)
}

fn bevelled(shapes: &mut Shapes, body: &Body, edges: Vec<u32>, parts: &Topology, size: f64) -> Result<Body> {
    chamfer(shapes, body, parts, &[Bevel { edges, size: BevelSize::Equal(size) }])
}

fn bevel_block(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes)?;
    let parts = topology(&shapes, &body)?;
    let edge = along_x(&parts, &Matrix::IDENTITY, &[(0.0, 20.0)]);
    let mut body = bevelled(&mut shapes, &body, edge, &parts, 2.0)?;
    let mut back = Matrix::IDENTITY;
    if case.name == "cover_turned" {
        let [x, y, z] = case.three("axis");
        let axis = Axis { origin: Vec3::ZERO, direction: v(x, y, z) * (1.0 / v(x, y, z).length()) };
        let angle = case.number("angle").to_radians();
        body = moved(&mut shapes, &body, &turn(&axis, angle)?)?;
        back = turn(&axis, -angle)?;
    }
    let parts = topology(&shapes, &body)?;
    let places: &[(f64, f64)] =
        if case.name == "cover_bevel_both" { &[(2.0, 20.0), (0.0, 18.0)] } else { &[(2.0, 20.0)] };
    let edges = along_x(&parts, &back, places);
    round(&mut shapes, &body, edges, &parts, case.number("r"))
}

fn step_block(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes)?;
    let tool = cuboid(&mut shapes, [42.0, 2.0, 2.0], [-1.0, -1.0, 19.0])?;
    let body = body::cut(&shapes, &body, &[&tool])?;
    let places: &[(f64, f64)] =
        if case.name == "cover_step_five" { &[(1.0, 20.0), (0.0, 19.0)] } else { &[(1.0, 20.0)] };
    rounded_at(&mut shapes, &body, places, case.number("r"))
}

fn strip(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let low = cuboid(&mut shapes, [40.0, 30.0, 18.0], [0.0; 3])?;
    let lip = cuboid(&mut shapes, [40.0, 3.0, 20.0], [0.0; 3])?;
    let body = body::join(&shapes, &[&low, &lip])?;
    rounded_at(&mut shapes, &body, &[(0.0, 20.0)], case.number("r"))
}

/// A bar with a bevel or a step of 1 around its rim; the rounded edge is the one on the upper face.
fn bar(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let mut body = cylinder(&mut shapes, [0.0; 2], 10.0, 0.0, 20.0)?;
    if case.name == "cover_bar_bevel" {
        let parts = topology(&shapes, &body)?;
        let edge = rim(&parts, 10.0, 20.0);
        body = bevelled(&mut shapes, &body, edge, &parts, 1.0)?;
    } else {
        let outer = cylinder(&mut shapes, [0.0; 2], 11.0, 19.0, 21.0)?;
        let inner = cylinder(&mut shapes, [0.0; 2], 9.0, 18.0, 22.0)?;
        let ring = body::cut(&shapes, &outer, &[&inner])?;
        body = body::cut(&shapes, &body, &[&ring])?;
    }
    let parts = topology(&shapes, &body)?;
    let edges = rim(&parts, 9.0, 20.0);
    round(&mut shapes, &body, edges, &parts, case.number("r"))
}

fn inner_filled(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let base = ledge(&mut shapes)?;
    let fill = if case.name == "cover_inner_bevel" {
        let across = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        raised(&mut shapes, across, polygon(&[(5.0, 5.0), (6.0, 5.0), (5.0, 6.0)]), 0.0, 40.0)?
    } else {
        cuboid(&mut shapes, [40.0, 1.0, 1.0], [0.0, 5.0, 5.0])?
    };
    let body = body::join(&shapes, &[&base, &fill])?;
    rounded_at(&mut shapes, &body, &[(6.0, 5.0)], case.number("r"))
}

/// A hole or a rod beside the outer edge: `bottom` is where a hole ends.
fn beside(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes)?;
    let (y, big) = (case.number("y"), case.number("big"));
    let body = if case.name.starts_with("hole_") {
        let tool = cylinder(&mut shapes, [20.0, y], big, case.number("bottom"), 25.0)?;
        body::cut(&shapes, &body, &[&tool])?
    } else {
        let (from, to) = if case.name.starts_with("pin_across") { (5.0, 30.0) } else { (20.0, 25.0) };
        let pin = cylinder(&mut shapes, [20.0, y], big, from, to)?;
        body::join(&shapes, &[&body, &pin])?
    };
    rounded_at(&mut shapes, &body, &[(0.0, 20.0)], case.number("r"))
}

fn square_pin(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes)?;
    let pin = cuboid(&mut shapes, [4.0, 4.0, 5.0], [18.0, 2.0, 20.0])?;
    let body = body::join(&shapes, &[&body, &pin])?;
    rounded_at(&mut shapes, &body, &[(0.0, 20.0)], case.number("r"))
}

fn beside_inner(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let base = ledge(&mut shapes)?;
    let (y, big) = (case.number("y"), case.number("big"));
    let body = if case.name.starts_with("pin_") {
        let pin = cylinder(&mut shapes, [20.0, y], big, 5.0, 25.0)?;
        body::join(&shapes, &[&base, &pin])?
    } else {
        let tool = cylinder(&mut shapes, [20.0, y], big, -2.0, 28.0)?;
        body::cut(&shapes, &base, &[&tool])?
    };
    rounded_at(&mut shapes, &body, &[(5.0, 5.0)], case.number("r"))
}

fn rim_holes(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let mut body = cylinder(&mut shapes, [0.0; 2], 10.0, 0.0, 20.0)?;
    let at = case.number("at");
    for turned in case.list("turns") {
        let (sine, cosine) = turned.to_radians().sin_cos();
        let tool = cylinder(&mut shapes, [at * cosine, at * sine], 1.5, -1.0, 29.0)?;
        body = body::cut(&shapes, &body, &[&tool])?;
    }
    let parts = topology(&shapes, &body)?;
    let edges = rim(&parts, 10.0, 20.0);
    round(&mut shapes, &body, edges, &parts, case.number("r"))
}

fn walls(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let name = case.name.as_str();
    let (body, at) = if name.starts_with("wall_groove") {
        let body = cuboid(&mut shapes, [40.0, case.number("back"), 20.0], [0.0; 3])?;
        let tool = cuboid(&mut shapes, [42.0, 6.0, 20.0], [-1.0, 10.0, 10.0])?;
        (body::cut(&shapes, &body, &[&tool])?, (10.0, 10.0))
    } else if name.starts_with("wall_ledge") {
        let body = ledge(&mut shapes)?;
        let tool = cuboid(&mut shapes, [42.0, 30.0, 30.0], [-1.0, 8.0, -1.0])?;
        (body::cut(&shapes, &body, &[&tool])?, (5.0, 5.0))
    } else if name.starts_with("wall_corner") {
        let body = block(&mut shapes)?;
        let tool = cuboid(&mut shapes, [30.0, 30.0, 40.0], [20.0, 3.0, -1.0])?;
        (body::cut(&shapes, &body, &[&tool])?, (0.0, 20.0))
    } else {
        let body = block(&mut shapes)?;
        let wall = cuboid(&mut shapes, [40.0, 27.0, 10.0], [0.0, 3.0, 20.0])?;
        (body::join(&shapes, &[&body, &wall])?, (0.0, 20.0))
    };
    rounded_at(&mut shapes, &body, &[at], case.number("r"))
}

fn rounded(case: &Case) -> Result<Ours> {
    let name = case.name.as_str();
    match name {
        _ if name.starts_with("cover_bevel") || name == "cover_turned" => bevel_block(case),
        _ if name.starts_with("cover_step") => step_block(case),
        _ if name.starts_with("cover_strip") => strip(case),
        _ if name.starts_with("cover_bar") => bar(case),
        _ if name.starts_with("cover_inner") => inner_filled(case),
        _ if name.starts_with("hole_rim") => rim_holes(case),
        _ if name.starts_with("hole_inner") || name.starts_with("pin_inner") => beside_inner(case),
        "pin_square" => square_pin(case),
        _ if name.starts_with("hole_") || name.starts_with("pin_") => beside(case),
        _ if name.starts_with("wall_") => walls(case),
        _ => panic!("a case that this test does not know: {name}"),
    }
}

// ---- cones, angles and what has to be refused ----

/// The straight edge along z at x and y, in the frame `back` of the case.
fn along_z(parts: &Topology, back: &Matrix, x: f64, y: f64) -> Vec<u32> {
    let mut found = Vec::new();
    for (number, edge) in parts.edges.iter().enumerate() {
        let Segment { ref curve, start, end } = edge.curve;
        let ends = [start, (start + end) / 2.0, end].map(|t| back.point(curve.point(t)));
        if ends.iter().all(|p| near(p.x, x) && near(p.y, y)) {
            found.push(number as u32);
        }
    }
    assert!(!found.is_empty(), "no edge at x = {x}, y = {y}");
    found
}

/// A cross-section with one corner rounded: raised by `long`, or turned around the z axis.
fn section(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let corners: Vec<(f64, f64)> = case.rows("profile").iter().map(|row| (row[0], row[1])).collect();
    let (x, y) = corners[case.number("corner") as usize];
    let r = case.number("r");
    if case.name.starts_with("cone_") || case.name.starts_with("angle_knife") || case.name.starts_with("angle_rim") {
        let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
        let borders = [polygon(&corners)];
        let turned = Revolve { place, borders: &borders, axis, start: 0.0, end: TAU, solid: true };
        let body = revolve(&mut shapes, &turned)?;
        let parts = topology(&shapes, &body)?;
        let edges = rim(&parts, x, y);
        return round(&mut shapes, &body, edges, &parts, r);
    }
    let low = case.number("low");
    let mut body = raised(&mut shapes, Frame::WORLD, polygon(&corners), low, low + case.number("long"))?;
    let mut back = Matrix::IDENTITY;
    if case.name == "angle_turned" {
        let [a, b, c] = case.three("axis");
        let axis = Axis { origin: Vec3::ZERO, direction: v(a, b, c) * (1.0 / v(a, b, c).length()) };
        let angle = case.number("angle").to_radians();
        body = moved(&mut shapes, &body, &turn(&axis, angle)?)?;
        back = turn(&axis, -angle)?;
    }
    let parts = topology(&shapes, &body)?;
    let edges = along_z(&parts, &back, x, y);
    round(&mut shapes, &body, edges, &parts, r)
}

fn refused(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let r = case.number("r");
    match case.name.as_str() {
        "refused_thin_plate" => {
            let body = cuboid(&mut shapes, [40.0, 30.0, 5.0], [0.0; 3])?;
            rounded_at(&mut shapes, &body, &[(0.0, 5.0)], r)
        }
        "refused_radius_zero" => {
            let body = block(&mut shapes)?;
            rounded_at(&mut shapes, &body, &[(0.0, 20.0)], r)
        }
        "refused_smooth_edge" => {
            let body = block(&mut shapes)?;
            let parts = topology(&shapes, &body)?;
            let edges = along_x(&parts, &Matrix::IDENTITY, &[(0.0, 20.0)]);
            let rounding = Rounding { edges, radius: Radius::Constant(3.0), smooth: false };
            let body = fillet(&mut shapes, &body, &parts, &[rounding], true).expect("the first rounding");
            rounded_at(&mut shapes, &body, &[(3.0, 20.0)], r)
        }
        "refused_disc" => {
            let body = cylinder(&mut shapes, [0.0; 2], 10.0, 0.0, 20.0)?;
            let parts = topology(&shapes, &body)?;
            let edges = rim(&parts, 10.0, 20.0);
            round(&mut shapes, &body, edges, &parts, r)
        }
        name => panic!("a case that this test does not know: {name}"),
    }
}

/// Every case runs, also after one that panics.
fn guarded(case: &Case, make: fn(&Case) -> Result<Ours>) -> Result<Ours> {
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| make(case)));
    run.unwrap_or_else(|panic| {
        let text = panic.downcast_ref::<String>().cloned();
        let text = text.or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()));
        Err(num::Error::broken(format!("panic in {}: {}", case.name, text.unwrap_or_default())))
    })
}

#[test]
fn roundings_wide() {
    compare("roundings-wide", |case| guarded(case, rounded));
}

#[test]
fn roundings_wide_more() {
    compare("roundings-wide_more", |case| {
        let way = if case.name.starts_with("refused_") { refused } else { section };
        guarded(case, way)
    });
}
