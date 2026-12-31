// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Regular prisms and pyramids.

use super::check;
use crate::outline::SAME;
use crate::sew;
use body::{Body, Shapes};
use geom::Frame;
use num::{Error, Result, Vec3};
use std::f64::consts::{PI, TAU};

/// The most sides of a prism. Whoever wants more wants a cylinder.
const MOST: u32 = 10_000;

/// A prism over a regular polygon, or a pyramid when the radii differ; 0 is a tip. The `radii` run from the axis, z of
/// the frame, to the corners of the lower end around the origin and of the upper end, `height` above it. The first
/// corner lies on the x axis. The distance from the axis to a side is the radius times the cosine of π / `sides`.
///
/// Refused: fewer than 3 or more than 10,000 sides, a height, a radius or a side of the polygon of 1e-6 mm or less, and
/// both radii 0.
pub fn pyramid(shapes: &mut Shapes, place: &Frame, sides: u32, radii: [f64; 2], height: f64) -> Result<Body> {
    check("a pyramid", place, &[radii[0], radii[1], height])?;
    let least = 2.0 * (PI / f64::from(sides.max(3))).sin();
    let fits = (3..=MOST).contains(&sides) && height > SAME && radii != [0.0, 0.0];
    if !(fits && radii.iter().all(|r| *r == 0.0 || *r * least > SAME)) {
        let [bottom, top] = radii;
        return Err(Error::refused(format!(
            "a pyramid with {sides} sides, {height} mm high, with the radii {bottom} mm and {top} mm"
        )));
    }
    let end = |radius: f64, height: f64| -> Vec<Vec3> {
        let angle = |i: u32| (TAU * f64::from(i) / f64::from(sides)).sin_cos();
        let corner = |(sin, cos): (f64, f64)| place.point(Vec3::new(radius * cos, radius * sin, height));
        (0..sides).map(|i| corner(angle(i))).collect()
    };
    let (low, high) = (end(radii[0], 0.0), end(radii[1], height));
    let mut faces = Vec::new();
    if radii[0] > 0.0 {
        faces.push(vec![low.iter().rev().copied().collect()]);
    }
    if radii[1] > 0.0 {
        faces.push(vec![high.clone()]);
    }
    // Corners that fall together at a tip become one in `sew`.
    faces.extend((0..low.len()).map(|i| {
        let next = (i + 1) % low.len();
        vec![vec![low[i], low[next], high[next], high[i]]]
    }));
    sew(shapes, &faces)
}
