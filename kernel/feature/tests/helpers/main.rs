// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Helping planes, axes, points and places.

mod axes_and_points;
mod best;
mod marked;
mod pipe;
mod places;
mod planes;

use geom::{Curve, Frame, Segment};
use num::Vec3;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn close(one: Vec3, other: Vec3, limit: f64) {
    assert!((one - other).length() <= limit, "{one:?} is not {other:?}");
}

/// A plane by a place and its normal.
fn plane(origin: Vec3, z: Vec3) -> Frame {
    Frame::around(origin, z).unwrap()
}

fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn circle(origin: Vec3, z: Vec3, radius: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: plane(origin, z), radius }, start: 0.0, end: std::f64::consts::TAU }
}
