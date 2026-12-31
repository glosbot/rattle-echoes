// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies that change their shape as a whole: every volume against a formula worked out by hand.

mod affine;
mod course;
mod emboss;
mod net;
mod wrap;

use body::{Body, Shapes, astray, measure, topology};
use feature::{End, cone, cuboid};
use geom::{Curve, Frame, Segment, Surface};
use num::{Result, Vec3};
use sketch::Area;
use std::f64::consts::TAU;

/// The largest distance to the exact shape that these tests ask for, in millimetres.
const WITHIN: f64 = 1e-5;

/// So much of a volume may be missing where a face is no simple one: `measure` gives back all but about a millionth of what
/// the facets cut off. The judges and the places of corners look closer.
const FACETS: f64 = 2e-6;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A block between two corners.
fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Body {
    cuboid(shapes, &Frame { origin: (low + high) / 2.0, ..Frame::WORLD }, high - low).unwrap()
}

/// A round bar from one place to another.
fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

/// A closed solid of this volume, within a part of it, whose edges lie where its mesh has them.
fn sound(shapes: &Shapes, body: &Body, volume: f64, part: f64) {
    body.mesh.check().unwrap();
    let measured = measure(shapes, body).unwrap().volume;
    assert!(
        (measured / volume - 1.0).abs() < part,
        "volume {measured}, expected {volume}: {:e}",
        measured / volume - 1.0
    );
    assert!(astray(shapes, body).unwrap().is_empty());
}

/// How many faces lie on planes, cylinders, cones, balls, rings and splines.
fn kinds(shapes: &Shapes, body: &Body) -> [usize; 6] {
    let mut kinds = [0; 6];
    for face in topology(shapes, body).unwrap().faces {
        kinds[match shapes.surfaces[face.surface as usize] {
            Surface::Plane { .. } => 0,
            Surface::Cylinder { .. } => 1,
            Surface::Cone { .. } => 2,
            Surface::Sphere { .. } => 3,
            Surface::Torus { .. } => 4,
            Surface::Spline(_) => 5,
        }] += 1;
    }
    kinds
}

/// Refused with these words, and not because nobody has written it.
fn refused<T>(result: Result<T>, words: &str) {
    match result {
        Ok(_) => panic!("not refused: {words}"),
        Err(error) => {
            assert!(error.text.contains(words), "{}", error.text);
            assert!(!error.text.contains("not written"), "{}", error.text);
        }
    }
}

fn polygon(corners: &[[f64; 2]]) -> Area {
    let at = |i: usize| v(corners[i % corners.len()][0], corners[i % corners.len()][1], 0.0);
    let border = (0..corners.len()).map(|i| {
        let way = at(i + 1) - at(i);
        let curve = Curve::Line { origin: at(i), direction: way.unit().unwrap() };
        (i as u32, Segment { curve, start: 0.0, end: way.length() })
    });
    Area { place: Frame::WORLD, borders: vec![border.collect()], size: 0.0, centre: Vec3::ZERO }
}

fn disc(x: f64, y: f64, radius: f64) -> Area {
    let curve = Curve::Circle { frame: Frame { origin: v(x, y, 0.0), ..Frame::WORLD }, radius };
    let border = vec![(0, Segment { curve, start: 0.0, end: TAU })];
    Area { place: Frame::WORLD, borders: vec![border], size: 0.0, centre: Vec3::ZERO }
}

/// The integral of a function by the rule of Simpson, for formulas without a closed form.
fn integral(from: f64, to: f64, f: impl Fn(f64) -> f64) -> f64 {
    let n = 400;
    let step = (to - from) / f64::from(n);
    let weight = |i| if i == 0 || i == n { 1.0 } else { f64::from(2 + 2 * (i % 2)) };
    (0..=n).map(|i| weight(i) * f(from + step * f64::from(i))).sum::<f64>() * step / 3.0
}
