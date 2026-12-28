// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Revolve.

mod carafe;
mod desk;
mod fruit;
mod glass;
mod kettle;
mod pulley;
mod vessel;

use crate::Example;
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    sketch::Border,
    solid::{Revolve, revolve},
};
use std::f64::consts::TAU;

pub(super) const ABOUT: &str = "Turns a flat outline around an axis and makes a body of it: all the way round, part of \
                                the way, or until it meets something.";

pub(super) const EXAMPLES: &[Example] =
    &[carafe::EXAMPLE, pulley::EXAMPLE, kettle::EXAMPLE, desk::EXAMPLE, fruit::EXAMPLE];

/// The upright plane through the axis that stands at `foot`: x goes away from the axis and y up.
fn upright(foot: Vec3) -> Frame {
    Frame { origin: foot, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

/// The upright axis through a point.
fn axis(foot: Vec3) -> Axis {
    Axis { origin: foot, direction: Vec3::Z }
}

/// An area in the upright plane at `foot`, its outer border and then its holes, turned from one angle to another, in
/// degrees from the plane.
fn turned_area(shapes: &mut Shapes, foot: Vec3, borders: &[Border], from: f64, to: f64) -> Result<Body> {
    let step = Revolve {
        place: upright(foot),
        borders,
        axis: axis(foot),
        start: from.to_radians(),
        end: to.to_radians(),
        solid: true,
    };
    revolve(shapes, &step)
}

/// The same of one outline.
fn turned(shapes: &mut Shapes, foot: Vec3, outline: &Border, from: f64, to: f64) -> Result<Body> {
    turned_area(shapes, foot, std::slice::from_ref(outline), from, to)
}

/// The same all the way round.
fn round(shapes: &mut Shapes, foot: Vec3, outline: &Border) -> Result<Body> {
    turned(shapes, foot, outline, 0.0, TAU.to_degrees())
}

/// The outlines as thin flat wires in the upright plane at `foot`, to show what was turned.
fn flat(shapes: &mut Shapes, foot: Vec3, borders: &[Border]) -> Result<Body> {
    let plane = upright(foot);
    let into = echoes_kernel::Matrix { x: plane.x, y: plane.y, z: plane.z, origin: plane.origin };
    let moved = |piece: &Segment| piece.moved(&into).ok_or_else(|| Error::broken("the axes of the plane do not fit"));
    let pieces = borders.iter().flatten().map(|(_, piece)| moved(piece)).collect::<Result<Vec<_>>>()?;
    crate::draw::wires(shapes, &pieces, 0.8)
}

/// The smooth curve through these points of an outline, given as distance from the axis and height.
fn spline(points: &[(f64, f64)]) -> Result<Segment> {
    let points: Vec<Vec3> = points.iter().map(|&(x, y)| Vec3::new(x, y, 0.0)).collect();
    let curve = Spline::through_with(&points, false, &vec![None; points.len()])?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(curve.into()), start, end })
}

/// Pappus's rule: the volume that a counter-clockwise outline sweeps when it turns through `angle` radians. It is the
/// angle times the sum of x over the area, which is the integral of x²/2 dy along the outline (Gauss, five points). An
/// outline left of the axis sums up below 0, so the sign is dropped.
fn pappus(outline: &Border, angle: f64) -> f64 {
    const GAUSS: [(f64, f64); 5] = [
        (-0.906179845938664, 0.236926885056189),
        (-0.538469310105683, 0.478628670499366),
        (0.0, 0.568888888888889),
        (0.538469310105683, 0.478628670499366),
        (0.906179845938664, 0.236926885056189),
    ];
    let mut sum = 0.0;
    for (_, piece) in outline {
        let mut cuts = vec![piece.start, piece.end];
        if let Curve::Spline(curve) = &piece.curve {
            let (low, high) = (piece.start.min(piece.end), piece.start.max(piece.end));
            cuts.extend(curve.knots.iter().copied().filter(|knot| low < *knot && *knot < high));
            cuts.sort_by(f64::total_cmp);
            if piece.end < piece.start {
                cuts.reverse();
            }
        } else {
            let step = (piece.end - piece.start) / 16.0;
            cuts = (0..=16).map(|i| piece.start + step * f64::from(i)).collect();
        }
        for pair in cuts.windows(2) {
            let (middle, half) = ((pair[0] + pair[1]) / 2.0, (pair[1] - pair[0]) / 2.0);
            for (at, weight) in GAUSS {
                let [point, way, _] = piece.curve.derivatives(middle + half * at);
                sum += weight * half * point.x * point.x / 2.0 * way.y;
            }
        }
    }
    (angle * sum).abs()
}
