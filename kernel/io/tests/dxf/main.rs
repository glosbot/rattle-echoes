// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! DXF: files of another program read, documents written and read back, blocks, dimensions, sketches, wrong input.

mod damaged;
mod foreign;
mod round;
mod sketches;
mod words;

use geom::{Curve, Frame, Segment, Spline};
use io::dxf::*;
use num::{Vec2, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// One of the files that `files/make.py` made with another program.
pub fn file(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/dxf/files/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

pub fn at(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

pub fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

/// Angles in degrees.
pub fn arc(centre: Vec3, radius: f64, from: f64, to: f64) -> Segment {
    let frame = Frame { origin: centre, ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start: from.to_radians(), end: to.to_radians() }
}

pub fn circle(centre: Vec3, radius: f64) -> Segment {
    arc(centre, radius, 0.0, 360.0)
}

pub fn spline(degree: usize, knots: &[f64], points: &[Vec3], weights: &[f64]) -> Segment {
    let spline = Spline { degree, knots: knots.to_vec(), points: points.to_vec(), weights: weights.to_vec() };
    spline.check().unwrap();
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

pub fn on(layer: &str, shape: Shape) -> Entity {
    Entity::new(layer, shape)
}

pub fn drawing(entities: Vec<Entity>) -> Document {
    Document { units: Units::Millimetres, entities, ..Document::default() }
}

pub fn dimension(kind: Measured) -> Dimension {
    let style = "Standard".into();
    Dimension { plane: Frame::WORLD, kind, words: String::new(), words_at: None, style, picture: None }
}

/// A closed outline of straight lines, as single lines.
pub fn outline_of(corners: &[[f64; 2]]) -> Vec<Entity> {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(a, b)| on("0", Shape::Curve(line(at(a[0], a[1]), at(b[0], b[1]))))).collect()
}

pub fn near(a: Vec3, b: Vec3, within: f64) {
    assert!((a - b).length() <= within, "{a:?}, and not {b:?}");
}

/// Two curves are one: the same ends and points between them, walked in either direction. A closed one may begin anywhere
/// that lies a 32nd part of a round further, or half as much.
pub fn same_way(a: &Segment, b: &Segment, within: f64) -> bool {
    const PARTS: i32 = 64;
    let point = |piece: &Segment, i: i32| {
        let part = f64::from(i) / f64::from(PARTS);
        piece.curve.point(piece.start + (piece.end - piece.start) * part)
    };
    let closed = |piece: &Segment| (piece.start_point() - piece.end_point()).length() < within;
    if closed(a) != closed(b) {
        return false;
    }
    if let (true, Curve::Circle { frame, radius }, Curve::Circle { frame: other, radius: size }) =
        (closed(a), &a.curve, &b.curve)
    {
        let axes = frame.z.cross(other.z).length();
        return (frame.origin - other.origin).length() < within && (radius - size).abs() < within && axes < within;
    }
    let starts = if closed(a) { PARTS } else { 1 };
    (0..starts).any(|first| {
        let on = |i: i32| if closed(a) { (i + first).rem_euclid(PARTS) } else { i };
        [false, true].into_iter().any(|back| {
            (0..=PARTS).all(|i| (point(a, i) - point(b, on(if back { PARTS - i } else { i }))).length() <= within)
        })
    })
}

/// The total size of areas.
pub fn size(sketch: &Sketch) -> f64 {
    sketch.filled().unwrap().iter().map(|area| area.size).sum()
}

pub fn turned(origin: Vec3, degrees: f64) -> Frame {
    let (sin, cos) = (degrees / 360.0 * TAU).sin_cos();
    Frame { origin, x: at(cos, sin), y: at(-sin, cos), z: Vec3::Z }
}

pub fn corner(x: f64, y: f64, bulge: f64) -> Corner {
    Corner { point: Vec2::new(x, y), bulge }
}
