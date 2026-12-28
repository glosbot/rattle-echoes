// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sheets and solids for the tests, and how they are measured.

use body::faces::Piece;
use body::{Body, Measure, Shapes, astray, measure, topology};
use feature::surface::stitch_pieces;
use feature::{Axis, Extrude, Revolve, extrude, revolve};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Fault, Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

pub fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

/// A chain of lines in the x-y plane, closed when asked.
pub fn lines(corners: &[[f64; 2]], closed: bool) -> Border {
    let p = |i: usize| at(corners[i % corners.len()][0], corners[i % corners.len()][1], 0.0);
    let count = corners.len() - usize::from(!closed);
    (0..count).map(|i| (i as u32, line(p(i), p(i + 1)))).collect()
}

pub fn rectangle(low: [f64; 2], high: [f64; 2]) -> Border {
    lines(&[low, [high[0], low[1]], high, [low[0], high[1]]], true)
}

/// A part of a circle in the x-y plane.
pub fn arc(centre: [f64; 2], radius: f64, start: f64, end: f64) -> Border {
    let frame = Frame { origin: at(centre[0], centre[1], 0.0), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start, end })]
}

pub fn circle(centre: [f64; 2], radius: f64) -> Border {
    arc(centre, radius, 0.0, TAU)
}

/// The x-y plane at a height.
pub fn level(z: f64) -> Frame {
    Frame { origin: at(0.0, 0.0, z), ..Frame::WORLD }
}

/// The plane through a point with a normal.
pub fn plane(origin: Vec3, normal: Vec3) -> Frame {
    Frame::around(origin, normal.unit().expect("a direction")).expect("a frame")
}

/// A flat piece with holes.
pub fn flat_piece(place: Frame, outline: &Border, holes: &[Border]) -> Piece {
    let curves = |border: &Border| -> Vec<Segment> { border.iter().map(|(_, curve)| curve.clone()).collect() };
    let holes: Vec<Vec<Segment>> = holes.iter().map(curves).collect();
    Piece::outlined(Surface::Plane { frame: place }, &curves(outline), &holes).expect("a flat piece")
}

/// A flat sheet with holes, whose front looks along z of its place.
pub fn flat(shapes: &mut Shapes, place: Frame, outline: &Border, holes: &[Border]) -> Body {
    let piece = flat_piece(place, outline, holes);
    let mut made = stitch_pieces(shapes, &[piece], 1e-6, false).expect("a flat sheet");
    assert_eq!(made.bodies.len(), 1);
    made.bodies.remove(0)
}

/// A border raised along z of its place: a wall, or a solid.
pub fn raised(shapes: &mut Shapes, place: Frame, border: Border, height: f64, solid: bool) -> Body {
    let step = Extrude { place, borders: &[border], start: 0.0, end: height, taper: [0.0; 2], solid };
    extrude(shapes, &step).expect("an extrusion")
}

/// An outline in the x-y plane turned a whole turn about the y axis.
pub fn turned(shapes: &mut Shapes, border: Border) -> Body {
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let step = Revolve { place: Frame::WORLD, borders: &[border], axis, start: 0.0, end: TAU, solid: true };
    revolve(shapes, &step).expect("a revolution")
}

/// The sound body with its size, and how many faces and edges it has.
#[track_caller]
pub fn size(shapes: &Shapes, body: &Body) -> (Measure, usize, usize) {
    assert!(!body.mesh.triangles.is_empty(), "nothing is left");
    assert!(astray(shapes, body).expect("edges").is_empty(), "a curve takes another way than the triangles");
    let parts = topology(shapes, body).expect("faces");
    (measure(shapes, body).expect("a size"), parts.faces.len(), parts.edges.len())
}

#[track_caller]
pub fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}");
}

/// The area to a millionth.
#[track_caller]
pub fn area(shapes: &Shapes, body: &Body, expected: f64) {
    near(size(shapes, body).0.area, expected, 1e-6 * expected);
}

#[track_caller]
pub fn refused<T>(result: Result<T>, word: &str) {
    match result {
        Err(Error { fault: Fault::Refused | Fault::Argument, text, .. }) => {
            assert!(text.contains(word), "{text}")
        }
        Err(other) => panic!("another error: {}", other.text),
        Ok(_) => panic!("not refused: {word}"),
    }
}
