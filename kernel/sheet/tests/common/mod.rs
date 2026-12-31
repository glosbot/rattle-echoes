// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What several tests need.
//!
//! The tests with `judged` in their names read their cases below CARGO_MANIFEST_DIR. The build with Rattle sets that
//! variable only where a file of the crate names it, so it stands here.
#![allow(dead_code)]

use area2d::Border;
use geom::{Curve, Frame, Segment};
use num::{Vec2, Vec3};

pub fn close(found: f64, right: f64) {
    assert!((found - right).abs() <= 1e-6 * right.abs().max(1.0), "{found} and not {right}");
}

pub fn polygon(corners: &[(f64, f64)]) -> Border {
    let at = |i: usize| Vec3::new(corners[i % corners.len()].0, corners[i % corners.len()].1, 0.0);
    let side = |i: usize| {
        let way = at(i + 1) - at(i);
        let curve = Curve::Line { origin: at(i), direction: way.unit().unwrap() };
        (i as u32, Segment { curve, start: 0.0, end: way.length() })
    };
    (0..corners.len()).map(side).collect()
}

pub fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64) -> Border {
    polygon(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
}

/// Clockwise, as the hole of an area.
pub fn round_hole(centre: Vec2, radius: f64) -> Border {
    let frame = Frame { origin: Vec3::new(centre.x, centre.y, 0.0), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: std::f64::consts::TAU, end: 0.0 })]
}

/// Volume, area, centre and box of the folded sheet.
pub fn size(shapes: &mut body::Shapes, sheet: &sheet::Sheet) -> body::Measure {
    let body = sheet.body(shapes).unwrap();
    body::measure(shapes, &body).unwrap()
}

/// Of the flat one.
pub fn flat_size(shapes: &mut body::Shapes, sheet: &sheet::Sheet) -> body::Measure {
    let body = sheet.flat_body(shapes).unwrap();
    body::measure(shapes, &body).unwrap()
}
