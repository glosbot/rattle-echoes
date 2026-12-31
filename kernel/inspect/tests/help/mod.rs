// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Small bodies for the tests of this crate, built from numbers.
#![allow(dead_code)]

use body::{Body, Shapes, Topology, cut, topology};
use feature::{Extrude, extrude};
use geom::{Curve, Frame, Segment};
use inspect::{Spot, Subject};
use num::{Result, Vec3};
use std::f64::consts::TAU;

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

/// The outline of a polygon in the plane z = 0, counter-clockwise.
pub fn polygon(corners: &[[f64; 2]]) -> Vec<(u32, Segment)> {
    let at = |i: usize| Vec3::new(corners[i % corners.len()][0], corners[i % corners.len()][1], 0.0);
    (0..).zip((0..corners.len()).map(|i| line(at(i), at(i + 1)))).collect()
}

/// A whole circle in the plane z = 0; a hole runs the other way.
pub fn circle(centre: [f64; 2], radius: f64, is_hole: bool) -> Vec<(u32, Segment)> {
    let frame = Frame { origin: Vec3::new(centre[0], centre[1], 0.0), ..Frame::WORLD };
    let (start, end) = if is_hole { (TAU, 0.0) } else { (0.0, TAU) };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start, end })]
}

/// A whole ellipse in the plane z = 0 with the half axes `a` along x and `b` along y.
pub fn ellipse(a: f64, b: f64) -> Vec<(u32, Segment)> {
    let frame = Frame::WORLD;
    vec![(0, Segment { curve: Curve::Ellipse { frame, major: a, minor: b }, start: 0.0, end: TAU })]
}

/// Borders raised from z = `low` to z = `high`.
pub fn prism(shapes: &mut Shapes, borders: &[Vec<(u32, Segment)>], low: f64, high: f64) -> Result<Body> {
    extrude(shapes, &Extrude { place: Frame::WORLD, borders, start: low, end: high, taper: [0.0; 2], solid: true })
}

/// A block between two corners.
pub fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    let corners = [[low.x, low.y], [high.x, low.y], [high.x, high.y], [low.x, high.y]];
    prism(shapes, &[polygon(&corners)], low.z, high.z)
}

/// The first body without the others.
pub fn without(shapes: &mut Shapes, body: &Body, others: &[&Body]) -> Result<Body> {
    cut(shapes, body, others)
}

/// A body with its faces, to make a `Subject` from.
pub struct Made {
    pub shapes: Shapes,
    pub body: Body,
    pub faces: Topology,
}

pub fn made(build: impl FnOnce(&mut Shapes) -> Result<Body>) -> Result<Made> {
    let mut shapes = Shapes::default();
    let body = build(&mut shapes)?;
    let faces = topology(&shapes, &body)?;
    Ok(Made { shapes, body, faces })
}

impl Made {
    pub fn subject(&self) -> Result<Subject<'_>> {
        Subject::new(&self.shapes, &self.body, &self.faces)
    }
}

/// The place of the skin at `p`, with a check that it lies there and looks along `out`.
pub fn spot(subject: &Subject, p: Vec3, out: Vec3) -> Result<Spot> {
    let near = subject.nearest(p)?;
    assert!(near.distance < 1e-6, "{p:?} is {} from the skin", near.distance);
    // At an edge several faces meet: take the one that looks the right way.
    let out = out.unit().expect("a direction");
    let mut best: Option<(f64, Spot)> = None;
    for face in 0..subject.topology().faces.len() as u32 {
        let Ok(spot) = subject.spot(face, p) else { continue };
        if (spot.point - p).length() > 1e-6 {
            continue;
        }
        let score = spot.normal.dot(out);
        if best.is_none_or(|best| score > best.0) {
            best = Some((score, spot));
        }
    }
    let (score, spot) = best.expect("a face lies at the point");
    assert!(score > 0.999, "no face at {p:?} looks along {out:?}: {score}");
    Ok(spot)
}
