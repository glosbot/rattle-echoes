// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Arcs turned about an axis that lies across their centre, and an elliptical head.

use crate::judged::Case;
use crate::make::{arc, line, outline, v, without};
use body::{Body, Shapes};
use feature::{Axis, Revolve};
use geom::{Curve, Frame, Segment};
use num::{Result, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

fn turned(shapes: &mut Shapes, pieces: Vec<Segment>, axis: Vec3, wide: f64) -> Result<Body> {
    let borders = [outline(pieces)];
    let axis = Axis { origin: Vec3::ZERO, direction: axis };
    let step = Revolve { place: Frame::WORLD, borders: &borders, axis, start: 0.0, end: wide, solid: true };
    feature::revolve(shapes, &step)
}

/// The arc around (`centre`, 0) from `first` to `last` degrees (180: up to the axis), turned about the y axis.
pub fn fruit(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let n = |name: &str| case.number(name);
    let (centre, r) = (n("centre"), n("r"));
    let end = (-centre / r).acos();
    let (first, last) = (n("first"), n("last"));
    let from = if first == 180.0 { -end } else { first.to_radians() };
    let to = if last == 180.0 { end } else { last.to_radians() };
    let curve = arc(centre, 0.0, r, from, to);
    let (start, stop) = (curve.start_point(), curve.end_point());
    let mut corners = vec![stop, v(0.0, stop.y, 0.0)];
    if first != 180.0 || last != 180.0 {
        corners.push(v(0.0, start.y, 0.0));
    }
    corners.push(start);
    let mut pieces = vec![curve];
    pieces.extend(corners.windows(2).filter(|w| (w[1] - w[0]).length() > 1e-6).map(|w| line(w[0], w[1])));
    turned(shapes, pieces, Vec3::Y, n("turn").to_radians().min(TAU))
}

/// A shell of half an ellipsoid with the radius `a` and the half axis `c` along x, cut to so many quarters.
pub fn head(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (a, c, thick) = (case.number("a"), case.number("c"), case.number("thick"));
    // The long axis of both runs along y of the sketch
    let frame = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: -Vec3::X, z: Vec3::Z };
    let quarter =
        |major: f64, minor: f64| Segment { curve: Curve::Ellipse { frame, major, minor }, start: -FRAC_PI_2, end: 0.0 };
    let pieces = vec![
        quarter(a, c),
        line(v(0.0, a, 0.0), v(0.0, a - thick, 0.0)),
        quarter(a - thick, c - thick).reversed(),
        line(v(c - thick, 0.0, 0.0), v(c, 0.0, 0.0)),
    ];
    let whole = turned(shapes, pieces, Vec3::X, TAU)?;
    const FAR: f64 = 100.0;
    let quarters = case.number("quarters");
    Ok(if quarters == 1.0 {
        let one = without(shapes, &whole, v(-FAR, -FAR, -FAR), v(FAR, 0.0, FAR));
        without(shapes, &one, v(-FAR, -FAR, -FAR), v(FAR, FAR, 0.0))
    } else if quarters == 2.0 {
        without(shapes, &whole, v(-FAR, -FAR, -FAR), v(FAR, 0.0, FAR))
    } else {
        without(shapes, &whole, v(-FAR, -FAR, 0.0), v(FAR, 0.0, FAR))
    })
}

pub fn make(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    if case.name.starts_with("head_") { head(shapes, case) } else { fruit(shapes, case) }
}
