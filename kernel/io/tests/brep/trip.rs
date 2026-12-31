// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies of all kinds that go through a file, for both formats.

use crate::bodies::{ball, bar, bend, cuboid, cut_ball, knob, moved, odd, plate, prism, ring, slit, v, vase};
use body::{Body, Shapes, cut, join, measure};
use geom::{Curve, Frame, Segment};
use io::brep::{Loose, Spot, Wire};
use io::exact::{self, Color, Instance, Model, Product};
use io::{Item, Part, Scene, step};
use num::{Matrix, Vec3};

/// Bodies whose faces lie on every kind of surface, with and without seams, poles and tips.
pub fn bodies(shapes: &mut Shapes) -> Vec<(&'static str, Body)> {
    let block = cuboid(shapes, v(0.0, 0.0, 0.0), v(20.0, 10.0, 6.0));
    let hollow = {
        let hole = cuboid(shapes, v(2.0, 2.0, 2.0), v(8.0, 8.0, 4.0));
        cut(shapes, &block, &[&hole]).unwrap()
    };
    let far = Matrix { origin: v(4000.0, -7000.0, 2500.0), ..Matrix::IDENTITY };
    let part = plate(shapes);
    let away = moved(shapes, &part, &far);
    let crossed = {
        let one = bar(shapes, 4.0, -10.0, 10.0);
        let other = bar(shapes, 3.0, -12.0, 12.0);
        let lying = moved(shapes, &other, &Matrix { x: Vec3::Y, y: Vec3::Z, z: Vec3::X, origin: Vec3::ZERO });
        join(shapes, &[&one, &lying]).unwrap()
    };
    let aside = Matrix { origin: v(12.0, 0.0, -10.0), ..Matrix::IDENTITY };
    vec![
        ("block", block),
        ("hollow", hollow),
        ("plate", part),
        ("far", away),
        ("knob", knob(shapes)),
        ("ball", ball(shapes, 5.0)),
        ("bar", bar(shapes, 3.0, -2.0, 9.0)),
        ("odd", odd(shapes)),
        ("prism", prism(shapes, &[[0.0, 0.0], [9.0, 0.0], [9.0, 4.0], [3.0, 7.0]])),
        ("slit", slit(shapes, 0.1)),
        ("bend", bend(shapes)),
        ("ring", ring(shapes, false, None)),
        ("ring_spline", ring(shapes, true, None)),
        ("ring_holes", ring(shapes, false, Some(aside))),
        ("ring_spline_holes", ring(shapes, true, Some(aside))),
        ("vase", vase(shapes, false)),
        ("vase_hole", vase(shapes, true)),
        ("cap", cut_ball(shapes, 3.0, 1.0)),
        ("ball_holed", cut_ball(shapes, 6.0, 2.0)),
        ("crossed", crossed),
    ]
}

/// The exact faces of a body.
pub fn model(shapes: &Shapes, name: &str, body: &Body) -> Model {
    let part = Part { name, body, look: None, faces: Vec::new() };
    let items = vec![Item { name, part: 0, place: None }];
    let made =
        step::model(&Scene { name, program: "test", shapes, looks: Vec::new(), parts: vec![part], items }).unwrap();
    assert!(made.notes.is_empty(), "{name}: {:?}", made.notes);
    made.model
}

/// Volume, area and centre of a body that is made of exact faces.
pub fn sizes(exact: &exact::Body) -> Result<(f64, f64, Vec3), num::Error> {
    let mut shapes = Shapes::default();
    let made = body::faces::body(&mut shapes, exact)?;
    let size = measure(&shapes, &made)?;
    Ok((size.volume, size.area, size.centre))
}

/// What a file makes of a model: its bytes, and what is read out of them again.
pub type Trip = dyn Fn(&Model) -> Result<(Vec<u8>, Model), io::Error>;

/// Sends every body through a file and compares. With `FILES=folder` in the environment the files are kept there, each with
/// what was measured, for a look with other programs.
pub fn all(through: &Trip, ending: &str) {
    let mut shapes = Shapes::default();
    let mut wrong = Vec::new();
    for (name, body) in bodies(&mut shapes) {
        let first = model(&shapes, name, &body);
        let (volume, area, centre) = sizes(&first.products[0].bodies[0]).unwrap();
        let back = through(&first);
        let folder = std::env::var("FILES");
        let (bytes, back) = match back {
            Ok(back) => back,
            Err(error) => {
                wrong.push(format!("{name}: {error}"));
                continue;
            }
        };
        if let Ok(folder) = folder {
            std::fs::write(format!("{folder}/{name}.{ending}"), &bytes).unwrap();
            let told = format!("{volume} {area} {} {} {}\n", centre.x, centre.y, centre.z);
            std::fs::write(format!("{folder}/{name}.txt"), told).unwrap();
        }
        let bodies: Vec<_> = back.placed(100).unwrap();
        if bodies.len() != 1 {
            wrong.push(format!("{name}: {} bodies", bodies.len()));
            continue;
        }
        match sizes(bodies[0].body) {
            Err(error) => wrong.push(format!("{name}: {error}")),
            Ok((v2, a2, c2)) => {
                // The meshes can differ, and with them the last digits
                let off = [(v2 - volume) / volume, (a2 - area) / area, (c2 - centre).length() / 1e2];
                if off.iter().any(|x| x.abs() > 1e-6) || !bodies[0].body.solid {
                    wrong.push(format!("{name}: {volume} {area} {centre:?} became {v2} {a2} {c2:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A small machine: a housing of two parts, a mirrored one, one that is enlarged, a sheet and a body with a hollow, with
/// names and colors, and curves and points beside it.
pub fn machine() -> (Model, Loose) {
    let mut shapes = Shapes::default();
    let all = bodies(&mut shapes);
    let one = |own: &str, name: &str| {
        let body = &all.iter().find(|(name, _)| *name == own).unwrap().1;
        model(&shapes, name, body).products.remove(0).bodies.remove(0)
    };
    let (mut bracket, mut wheel) = (one("odd", "bracket"), one("ring", "wheel"));
    let mut hollow = one("hollow", "box, with; marks");
    let red = Color { name: "Signal red".into(), rgb: [0.8, 0.1, 0.05], opacity: 1.0 };
    let blue = Color { name: String::new(), rgb: [0.125, 0.25, 1.0], opacity: 1.0 };
    bracket.color = Some(red.clone());
    wheel.name = "Rad größer".into();
    wheel.faces[0].color = Some(blue.clone());
    hollow.color = Some(blue.clone());
    hollow.faces[2].color = Some(red.clone());
    hollow.faces[2].name = "front".into();
    // Only two faces of the block, which share an edge
    let mut sheet = hollow.clone();
    (sheet.name, sheet.color, sheet.solid) = ("sheet".into(), None, false);
    sheet.faces.iter_mut().for_each(|face| face.color = None);
    let keep = [0, 2].map(|i| sheet.shells[0].faces[i]);
    sheet = part_of(&sheet, &keep);
    let lean = 0.3f64;
    let turn = Matrix {
        x: v(lean.cos(), lean.sin(), 0.0),
        y: v(-lean.sin(), lean.cos(), 0.0),
        z: Vec3::Z,
        origin: v(50.0, 0.0, 10.0),
    };
    let mirror = Matrix { x: -Vec3::X, origin: v(-40.0, 5.0, 0.0), ..Matrix::IDENTITY };
    let double = Matrix { x: Vec3::X * 2.0, y: Vec3::Y * 2.0, z: Vec3::Z * 2.0, origin: v(0.0, 100.0, 0.0) };
    let only_moved = Matrix { origin: v(1.0, 2.0, -30.0), ..Matrix::IDENTITY };
    let place = |name: &str, product: usize, place: Matrix| Instance { name: name.into(), product, place };
    let products = vec![
        Product {
            name: "machine".into(),
            bodies: vec![hollow, sheet],
            parts: vec![place("left", 1, turn), place("right", 1, mirror), place("large", 2, double)],
        },
        Product {
            name: "unit".into(),
            bodies: vec![bracket],
            parts: vec![place("wheel 1", 2, only_moved), place("wheel 2", 2, turn)],
        },
        Product { name: "wheel".into(), bodies: vec![wheel], parts: Vec::new() },
    ];
    let circle = Curve::Circle { frame: Frame { origin: v(1.0, 2.0, 3.0), ..Frame::WORLD }, radius: 7.0 };
    let tilted = Frame::new(v(-3.0, 0.0, 4.0), v(1.0, 1.0, 1.0), v(1.0, -1.0, 0.0)).unwrap();
    let ellipse = Curve::Ellipse { frame: tilted, major: 6.0, minor: 2.5 };
    let line = |a: Vec3, b: Vec3| Segment {
        curve: Curve::Line { origin: a, direction: (b - a).unit().unwrap() },
        start: 0.0,
        end: (b - a).length(),
    };
    let arc = Segment { curve: circle.clone(), start: 2.0, end: 0.5 };
    let spline = Segment { curve: ellipse.clone(), start: 0.2, end: 2.9 }.to_spline();
    let domain = spline.domain();
    let wave = Segment { curve: Curve::Spline(spline.into()), start: domain.1, end: domain.0 };
    let wire = |name: &str, curves: Vec<Segment>| Wire { name: name.into(), color: Some(red.clone()), curves };
    let wires = vec![
        wire("axis", vec![line(v(0.0, 0.0, -50.0), v(0.0, 0.0, 50.0))]),
        wire("path", vec![line(v(30.0, 1.0, 0.0), arc.start_point()), arc.clone(), line(arc.end_point(), Vec3::ZERO)]),
        wire("ring", vec![Segment { curve: circle, start: 0.0, end: std::f64::consts::TAU }]),
        wire("oval", vec![Segment { curve: ellipse, start: -0.4, end: 2.0 }]),
        wire("wave", vec![wave]),
    ];
    let spots = vec![Spot { name: "pin".into(), color: Some(blue), at: v(1.5, -2.0, 1e3) }];
    (Model { products, roots: vec![0] }, Loose { wires, spots })
}

/// Some faces of a body as a surface body.
fn part_of(body: &exact::Body, faces: &[u32]) -> exact::Body {
    let mut result = body.clone();
    result.faces = faces.iter().map(|&face| body.faces[face as usize].clone()).collect();
    let mut numbers = std::collections::BTreeMap::new();
    let mut edges = Vec::new();
    for border in result.faces.iter_mut().flat_map(|face| &mut face.loops) {
        let exact::Loop::Edges(sides) = border else { continue };
        for side in sides {
            side.edge = *numbers.entry(side.edge).or_insert_with(|| {
                edges.push(body.edges[side.edge as usize].clone());
                edges.len() as u32 - 1
            });
        }
    }
    let mut corners = std::collections::BTreeMap::new();
    let mut points = Vec::new();
    for corner in edges.iter_mut().flat_map(|edge| [&mut edge.start, &mut edge.end]) {
        *corner = *corners.entry(*corner).or_insert_with(|| {
            points.push(body.corners[*corner as usize]);
            points.len() as u32 - 1
        });
    }
    (result.edges, result.corners) = (edges, points);
    result.shells = vec![exact::Shell { closed: false, faces: (0..faces.len() as u32).collect() }];
    result
}

/// Every body at its place: its name, whether it is a solid, its color, its volume, area and centre.
pub fn placed(model: &Model) -> Vec<(String, bool, Option<Color>, [f64; 5])> {
    let one = |placed: exact::Placed| {
        let (volume, area, centre) = sizes(placed.body).unwrap_or_else(|error| panic!("{}: {error}", placed.body.name));
        let scale = placed.place.even_scale().unwrap().abs();
        let centre = placed.place.point(centre);
        let sizes = [volume * scale.powi(3), area * scale * scale, centre.x, centre.y, centre.z];
        (placed.body.name.clone(), placed.body.solid, placed.body.color.clone(), sizes)
    };
    model.placed(1000).unwrap().into_iter().map(one).collect()
}

/// Whether numbers of bodies are the same but for their last digits.
pub fn near(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6 * (1.0 + a.abs()))
}

/// Points along the curves of a wire, in its direction.
pub fn along(wire: &Wire) -> Vec<f64> {
    let at = |curve: &Segment, i: i32| curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / 7.0);
    let points = wire.curves.iter().flat_map(|curve| (0..=7).map(|i| at(curve, i)).collect::<Vec<_>>());
    points.flat_map(|p| [p.x, p.y, p.z]).collect()
}
