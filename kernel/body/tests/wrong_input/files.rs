// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies from exact faces and from single pieces of surfaces.

use crate::{Call, NO_NUMBERS, check, error};
use body::Shapes;
use body::exact::{Body, Edge, Face, Instance, Loop, Model, Product, Shell, Side};
use body::faces::{Piece, body as made, sew};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Matrix, Vec3};

fn square(side: f64) -> Vec<Segment> {
    let corners = [Vec3::ZERO, Vec3::X * side, Vec3::new(side, side, 0.0), Vec3::Y * side];
    let ways = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y];
    let line =
        |i: usize| Segment { curve: Curve::Line { origin: corners[i], direction: ways[i] }, start: 0.0, end: side };
    (0..4).map(line).collect()
}

/// One triangle as a surface body.
fn triangle() -> Body {
    let corners = vec![Vec3::ZERO, Vec3::X, Vec3::Y];
    let edge = |a: usize, b: usize| {
        let way: Vec3 = corners[b] - corners[a];
        let curve = Curve::Line { origin: corners[a], direction: way.unit().unwrap() };
        let segment = Segment { curve, start: 0.0, end: way.length() };
        Edge { curve: segment, start: a as u32, end: b as u32 }
    };
    let edges = vec![edge(0, 1), edge(1, 2), edge(2, 0)];
    let sides = (0..3).map(|edge| Side { edge, forward: true }).collect();
    let face = Face {
        name: String::new(),
        color: None,
        surface: Surface::Plane { frame: Frame::WORLD },
        flipped: false,
        loops: vec![Loop::Edges(sides)],
    };
    let shells = vec![Shell { closed: false, faces: vec![0] }];
    Body { solid: false, corners, edges, faces: vec![face], shells, ..Body::default() }
}

type Change = (&'static str, &'static str, fn(&mut Body));

#[test]
fn faces_that_do_not_fit_are_refused() {
    let changes: [Change; 9] = [
        ("an edge that is not there", "does not exist", |b| {
            if let Loop::Edges(sides) = &mut b.faces[0].loops[0] {
                sides[0].edge = 99;
            }
        }),
        ("a corner that is not there", "does not exist", |b| b.edges[0].start = 99),
        ("a corner that is no number", "not a number", |b| b.corners[0].x = f64::NAN),
        ("a corner far away", "away", |b| b.corners.iter_mut().for_each(|p| *p = *p * 1e300)),
        ("a curve without an end", "not a number", |b| b.edges[0].curve.end = f64::NAN),
        ("a curve far away", "away", |b| b.edges[0].curve.end = 1e300),
        ("a radius that is none", "number", |b| {
            b.faces[0].surface = Surface::Cylinder { frame: Frame::WORLD, radius: f64::NAN };
        }),
        ("a radius below 0", "radius", |b| {
            b.faces[0].surface = Surface::Cylinder { frame: Frame::WORLD, radius: -1.0 };
        }),
        ("a solid that is open", "do not close", |b| b.solid = true),
    ];
    let mut shapes = Shapes::default();
    assert!(made(&mut shapes, &triangle()).is_ok());
    let mut table: Vec<Call> = Vec::new();
    for (name, word, change) in changes {
        let mut body = triangle();
        change(&mut body);
        table.push((name.into(), error(made(&mut shapes, &body)), word));
    }
    check(&table);
}

#[test]
fn pieces_and_limits_that_are_none() {
    let mut shapes = Shapes::default();
    let plane = Surface::Plane { frame: Frame::WORLD };
    let one = Piece::outlined(plane.clone(), &square(1.0), &[]).unwrap();
    let nothing = SplineSurface {
        degree_u: 0,
        degree_v: 0,
        knots_u: Vec::new(),
        knots_v: Vec::new(),
        points: Vec::new(),
        weights: Vec::new(),
    };
    let mut table: Vec<Call> = vec![
        ("no outline".into(), error(Piece::outlined(plane.clone(), &[], &[])), "without curves"),
        ("an outline of 0".into(), error(Piece::outlined(plane.clone(), &square(0.0), &[])), "area"),
        ("an empty hole".into(), error(Piece::outlined(plane.clone(), &square(1.0), &[Vec::new()])), "without curves"),
        ("no pieces".into(), error(sew(&mut shapes, &[], 0.01)), "no pieces"),
        ("pieces on each other".into(), error(sew(&mut shapes, &[one.clone(), one.clone()], 1e-3)), "no volume"),
        ("one open piece".into(), error(sew(&mut shapes, std::slice::from_ref(&one), 1e-3)), ""),
        ("an empty spline".into(), error(Piece::whole(nothing)), ""),
    ];
    for x in [0.0, -1.0, 1e-300].into_iter().chain(NO_NUMBERS) {
        let found = sew(&mut shapes, std::slice::from_ref(&one), x);
        table.push((format!("sew with a limit of {x}"), error(found), "limit"));
    }
    for x in NO_NUMBERS {
        let tube = Surface::Cylinder { frame: Frame::WORLD, radius: x };
        table.push((format!("outlined, radius {x}"), error(Piece::outlined(tube, &square(1.0), &[])), "number"));
        table.push((format!("an outline of {x}"), error(Piece::outlined(plane.clone(), &square(x), &[])), ""));
    }
    check(&table);
}

#[test]
fn a_model_with_numbers_that_lead_nowhere() {
    let model = |roots, part| Model {
        products: vec![Product {
            name: "a".into(),
            bodies: Vec::new(),
            parts: vec![Instance { name: String::new(), product: part, place: Matrix::IDENTITY }],
        }],
        roots,
    };
    // A product that is not there, and one inside itself, however high the limit
    for bad in [model(vec![3], 0), model(vec![0], 9), model(vec![0], 0)] {
        assert!(bad.placed(usize::MAX).is_none());
    }
    assert!(Model::default().placed(0).unwrap().is_empty());
}
