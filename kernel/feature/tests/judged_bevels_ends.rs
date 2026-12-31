// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ends of bevels and bevels beside round faces against OpenCascade, OpenSCAD and formulas: the cases of
//! `kernel/cases/judged/bevels_ends.txt` and `bevels_beside.txt`, made by `kernel/cases/judges/ops/bevels_*.py`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, Topology, cut, join, topology};
use feature::{Axis, Bevel, BevelSize, Extrude, Revolve, chamfer, extrude, pyramid, revolve};
use geom::{Curve, Frame, Segment, Surface};
use judged::{Case, compare};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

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

fn border(pieces: Vec<Segment>) -> Border {
    pieces.into_iter().enumerate().map(|(i, piece)| (i as u32, piece)).collect()
}

fn polygon(corners: &[[f64; 2]]) -> Border {
    let at = |i: usize| v(corners[i % corners.len()][0], corners[i % corners.len()][1], 0.0);
    border((0..corners.len()).map(|i| line(at(i), at(i + 1))).collect())
}

fn placed(shapes: &mut Shapes, place: Frame, border: Border, start: f64, end: f64) -> Result<Body> {
    extrude(shapes, &Extrude { place, borders: &[border], start, end, taper: [0.0; 2], solid: true })
}

fn raised(shapes: &mut Shapes, border: Border, start: f64, end: f64) -> Result<Body> {
    placed(shapes, Frame::WORLD, border, start, end)
}

fn rectangle(x: [f64; 2], y: [f64; 2]) -> Border {
    polygon(&[[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]])
}

fn circle(x: f64, y: f64, radius: f64) -> Border {
    border(vec![arc(x, y, radius, 0.0, TAU)])
}

/// What lies on the side of the plane through `origin` to which `normal` points is cut off.
fn cut_off(shapes: &mut Shapes, body: &Body, origin: Vec3, normal: Vec3) -> Result<Body> {
    let place = Frame::new(origin, normal, v(0.0, 1.0, 0.0)).expect("a plane");
    let beside = placed(shapes, place, rectangle([-45.0, 45.0], [-45.0, 45.0]), 0.0, 40.0)?;
    cut(shapes, body, &[&beside])
}

/// A body turned around the z axis; the border lies in the plane (r, z).
fn turned(shapes: &mut Shapes, border: Border) -> Result<Body> {
    let place = Frame::new(Vec3::ZERO, v(0.0, -1.0, 0.0), v(1.0, 0.0, 0.0)).expect("a plane");
    let axis = Axis { origin: Vec3::ZERO, direction: v(0.0, 0.0, 1.0) };
    let step = Revolve { place, borders: &[border], axis, start: 0.0, end: TAU, solid: true };
    revolve(shapes, &step)
}

/// A prism over an outline in (x, z), from y = 0 to y = wide.
fn upright(shapes: &mut Shapes, outline: &[[f64; 2]], wide: f64) -> Result<Body> {
    let place = Frame::new(Vec3::ZERO, v(0.0, -1.0, 0.0), v(1.0, 0.0, 0.0)).expect("a plane");
    placed(shapes, place, polygon(outline), -wide, 0.0)
}

/// The edges whose middle passes a test.
fn edges(parts: &Topology, choose: impl Fn(Vec3) -> bool) -> Vec<u32> {
    let middle = |curve: &Segment| curve.curve.point((curve.start + curve.end) / 2.0);
    let all = parts.edges.iter().enumerate();
    all.filter(|(_, edge)| choose(middle(&edge.curve))).map(|(number, _)| number as u32).collect()
}

/// Is the first face of an edge a plane?
fn first_flat(shapes: &Shapes, parts: &Topology, edge: u32) -> bool {
    let face = &parts.faces[parts.edges[edge as usize].faces[0] as usize];
    matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. })
}

fn made(shapes: &mut Shapes, body: &Body, edges: Vec<u32>, parts: &Topology, size: BevelSize) -> Result<judged::Ours> {
    let done = chamfer(shapes, body, parts, &[Bevel { edges, size }])?;
    ours::body(shapes, &done)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The body of a case of the ends, and whether an edge is one of those that get the bevel.
fn ends_body(shapes: &mut Shapes, case: &Case) -> Result<(Body, Box<dyn Fn(Vec3) -> bool>)> {
    let plate = |shapes: &mut Shapes| raised(shapes, rectangle([-20.0, 20.0], [-10.0, 10.0]), 0.0, 10.0);
    let on_edge = |p: Vec3| near(p.y, 10.0) && near(p.z, 10.0);
    let name = case.name.as_str();
    Ok(if name.starts_with("pin") || name.starts_with("hole") {
        let hole = name.starts_with("hole");
        let body = plate(shapes)?;
        let start = if hole { -1.0 } else { 0.0 };
        let round = circle(0.0, 10.0 + case.number("offset"), case.number("radius"));
        let round = raised(shapes, round, start, start + 16.0)?;
        let body = if hole { cut(shapes, &body, &[&round])? } else { join(shapes, &[&body, &round])? };
        (body, Box::new(on_edge))
    } else if name == "below_block" {
        let half = case.number("wide") / 2.0;
        let body = plate(shapes)?;
        let block = raised(shapes, rectangle([-half, half], [-5.0, 25.0]), 10.0, 16.0)?;
        (join(shapes, &[&body, &block])?, Box::new(move |p: Vec3| on_edge(p) && p.x.abs() > half))
    } else if name.starts_with("slant_rim") {
        let rod = raised(shapes, circle(0.0, 0.0, 10.0), 0.0, 30.0)?;
        let body = cut_off(shapes, &rod, v(0.0, 0.0, 20.0), v(0.5, 0.0, 1.0))?;
        (body, Box::new(|p: Vec3| p.z > 12.0 && p.x.hypot(p.y) > 9.0))
    } else if name.starts_with("arc") {
        let (lean, both) = (case.number("lean"), case.number("both") != 0.0);
        let rod = raised(shapes, circle(0.0, 0.0, 10.0), 0.0, 10.0)?;
        let body = cut_off(shapes, &rod, v(4.0, 0.0, 0.0), v(1.0, 0.0, lean))?;
        (body, Box::new(move |p: Vec3| near(p.z, 10.0) && (both || p.x < -5.0)))
    } else if name.starts_with("end") {
        let outline = [[0.0, 0.0], [30.0, 0.0], [30.0 + case.number("lean"), 10.0], [0.0, 10.0]];
        (upright(shapes, &outline, 20.0)?, Box::new(|p: Vec3| near(p.y, 0.0) && near(p.z, 10.0)))
    } else if name == "into_wall" {
        let outline = [[0.0, 0.0], [40.0, 0.0], [40.0, 16.0], [30.0, 16.0], [24.0, 10.0], [0.0, 10.0]];
        let body = upright(shapes, &outline, case.number("wide"))?;
        (body, Box::new(|p: Vec3| near(p.y, 0.0) && near(p.z, 10.0)))
    } else {
        let [radius, height] = [case.number("radius"), case.number("height")];
        let body = pyramid(shapes, &Frame::WORLD, case.number("sides") as u32, [radius, 0.0], height)?;
        let middle = v(radius / 2.0, 0.0, height / 2.0);
        (body, Box::new(move |p: Vec3| (p - middle).length() < 1e-6))
    })
}

#[test]
fn bevels_ends() {
    compare("bevels_ends", |case| {
        let mut shapes = Shapes::default();
        let (body, chosen) = ends_body(&mut shapes, case)?;
        let parts = topology(&shapes, &body)?;
        let picked = edges(&parts, chosen);
        let size = if case.name == "slant_rim_two" {
            let [first, second] = case.two("size");
            BevelSize::Two { first, second, flipped: !first_flat(&shapes, &parts, picked[0]) }
        } else {
            BevelSize::Equal(case.list("size")[0])
        };
        made(&mut shapes, &body, picked, &parts, size)
    });
}

/// The half cylinder above y = 0 and its straight edge at x = radius.
fn half(shapes: &mut Shapes, case: &Case) -> Result<judged::Ours> {
    let (radius, height) = (case.number("radius"), case.number("height"));
    let side = line(v(-radius, 0.0, 0.0), v(radius, 0.0, 0.0));
    let body = raised(shapes, border(vec![arc(0.0, 0.0, radius, 0.0, PI), side]), 0.0, height)?;
    let parts = topology(shapes, &body)?;
    let picked = edges(&parts, |p| near(p.x, radius) && near(p.y, 0.0));
    let size = case.list("size");
    let flipped = first_flat(shapes, &parts, picked[0]) != (case.word("first") == "flat");
    let size = match case.word("kind") {
        "equal" => BevelSize::Equal(size[0]),
        "two" => BevelSize::Two { first: size[0], second: size[1], flipped },
        "angle" => BevelSize::Angle { first: size[0], angle: size[1].to_radians(), flipped },
        other => panic!("no kind {other}"),
    };
    made(shapes, &body, picked, &parts, size)
}

/// The outline of a rim between a face that bends and another one, and the places of the rims.
fn rim(case: &Case) -> (Border, Vec<[f64; 2]>) {
    let up = v(0.0, 1.0, 0.0);
    let corner = |x: f64, y: f64| v(x, y, 0.0);
    match case.name.as_str() {
        "under_cap" => {
            let radius = 10f64.hypot(6.0);
            let cap = arc(0.0, 2.0, radius, 6f64.atan2(10.0), FRAC_PI_2);
            let pieces = vec![
                line(Vec3::ZERO, corner(10.0, 0.0)),
                line(corner(10.0, 0.0), corner(10.0, 8.0)),
                cap,
                line(corner(0.0, 2.0) + up * radius, Vec3::ZERO),
            ];
            (border(pieces), vec![[10.0, 8.0]])
        }
        "under_torus" => {
            let pieces = vec![
                line(Vec3::ZERO, corner(10.0, 0.0)),
                line(corner(10.0, 0.0), corner(10.0, 5.0)),
                arc(6.0, 2.0, 5.0, 3f64.atan2(4.0), FRAC_PI_2),
                line(corner(6.0, 7.0), corner(0.0, 7.0)),
                line(corner(0.0, 7.0), Vec3::ZERO),
            ];
            (border(pieces), vec![[10.0, 5.0]])
        }
        "ball_hole" => {
            let height = 84f64.sqrt();
            let turn = height.atan2(4.0);
            let pieces = vec![arc(0.0, 0.0, 10.0, -turn, turn), line(corner(4.0, height), corner(4.0, -height))];
            (border(pieces), vec![[4.0, height], [4.0, -height]])
        }
        other => panic!("no rim {other}"),
    }
}

#[test]
fn bevels_beside() {
    compare("bevels_beside", |case| {
        let mut shapes = Shapes::default();
        if case.name.starts_with("cone") {
            let lean = case.number("lean").to_radians();
            let outline = polygon(&[[0.0, 0.0], [12.0, 0.0], [12.0, 5.0], [0.0, 5.0 + 12.0 * lean.tan()]]);
            let body = turned(&mut shapes, outline)?;
            let parts = topology(&shapes, &body)?;
            let picked = edges(&parts, |p| near(p.z, 5.0) && near(p.x.hypot(p.y), 12.0));
            return made(&mut shapes, &body, picked, &parts, BevelSize::Equal(case.number("size")));
        }
        if case.name.starts_with("under") || case.name == "ball_hole" {
            let (outline, places) = rim(case);
            let body = turned(&mut shapes, outline)?;
            let parts = topology(&shapes, &body)?;
            let at = |p: Vec3| places.iter().any(|[r, z]| (p.x.hypot(p.y) - r).abs() < 1e-6 && near(p.z, *z));
            let picked = edges(&parts, at);
            return made(&mut shapes, &body, picked, &parts, BevelSize::Equal(case.number("size")));
        }
        half(&mut shapes, case)
    });
}
