// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Short ways to say what a body is.
#![allow(dead_code)]

use body::{Body, Shapes, cut};
use feature::{End, Extrude, Radius, Rounding};
use geom::{Curve, Frame, Segment};
use num::Vec3;
use sketch::Border;
use std::f64::consts::TAU;

pub use crate::bodies::v;

pub fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

pub fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Segment {
    let frame = Frame { origin: v(x, y, 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start, end }
}

pub fn outline(pieces: Vec<Segment>) -> Border {
    (0..).zip(pieces).collect()
}

pub fn polygon(corners: &[[f64; 2]]) -> Border {
    let at = |[x, y]: [f64; 2]| v(x, y, 0.0);
    let next = corners.iter().cycle().skip(1);
    outline(corners.iter().zip(next).map(|(a, b)| line(at(*a), at(*b))).collect())
}

pub fn whole(curve: Curve) -> Border {
    vec![(0, Segment { curve, start: 0.0, end: TAU })]
}

pub fn ellipse(major: f64, minor: f64) -> Border {
    whole(Curve::Ellipse { frame: Frame::WORLD, major, minor })
}

pub fn back(border: &Border) -> Border {
    border.iter().rev().map(|(name, piece)| (*name, piece.reversed())).collect()
}

pub fn pushed(shapes: &mut Shapes, borders: &[Border], start: f64, end: f64) -> Body {
    let step = Extrude { place: Frame::WORLD, borders, start, end, taper: [0.0; 2], solid: true };
    feature::extrude(shapes, &step).unwrap()
}

/// A box between two corners.
pub fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Body {
    let middle = Frame { origin: (low + high) / 2.0, ..Frame::WORLD };
    feature::cuboid(shapes, &middle, high - low).unwrap()
}

/// Without everything in the box from `low` to `high`.
pub fn without(shapes: &mut Shapes, body: &Body, low: Vec3, high: Vec3) -> Body {
    let lid = block(shapes, low, high);
    cut(shapes, body, &[&lid]).unwrap()
}

pub fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    feature::cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

/// Rounds the edges of a body whose middle is `chosen`.
pub fn rounded(shapes: &mut Shapes, body: &Body, radius: f64, chosen: impl Fn(Vec3) -> bool) -> num::Result<Body> {
    let topology = body::topology(shapes, body)?;
    let is_it = |edge: &body::Edge| {
        let Segment { curve, start, end } = &edge.curve;
        chosen(curve.point((start + end) / 2.0))
    };
    let edges = (0..).zip(&topology.edges).filter(|(_, edge)| is_it(edge)).map(|(number, _)| number).collect();
    let step = Rounding { edges, radius: Radius::Constant(radius), smooth: false };
    feature::fillet(shapes, body, &topology, &[step], true)
}
