// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Spline through points.

mod hull;
mod hull_fittings;
mod instrument;
mod lamp;
mod slide;

use crate::draw::{line, rectangle};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    sketch::{self, CurveKind, Drawing},
    solid::{Sweep, sweep},
};
use std::sync::Arc;

use crate::Example;

pub(super) const ABOUT: &str = "Draws a smooth curve that goes exactly through a row of points. At a point one can also \
                                say in which direction the curve has to run.";

pub(super) const EXAMPLES: &[Example] = &[lamp::EXAMPLE, instrument::EXAMPLE, hull::EXAMPLE, slide::EXAMPLE];

/// Adds a curve to a drawing as it is and gives its number.
fn put(drawing: &mut Drawing, kind: CurveKind) -> u32 {
    drawing.curves.push(sketch::Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

/// A spline or a line at another place, to show it beside the part.
fn placed(curve: &Segment, place: &dyn Fn(Vec3) -> Vec3) -> Result<Segment> {
    match &curve.curve {
        Curve::Spline(spline) => {
            let mut spline = (**spline).clone();
            for point in &mut spline.points {
                *point = place(*point);
            }
            Ok(Segment { curve: Curve::Spline(spline.into()), ..curve.clone() })
        }
        _ => line(place(curve.start_point()), place(curve.end_point())),
    }
}

/// A curve that lies in one plane as a thin wire of square section, so that one sees it.
fn wire(shapes: &mut Shapes, curve: &Segment, thickness: f64) -> Result<Body> {
    let way = curve.curve.tangent(curve.start).ok_or_else(|| Error::broken("a curve without a direction"))?;
    // Any direction across the curve: one of the axes is far enough from it.
    let other = if way.z.abs() < 0.7 { Vec3::Z } else { Vec3::Y };
    let place = Frame::new(curve.start_point(), way, other.cross(way));
    let place = place.ok_or_else(|| Error::broken("a curve without a plane across it"))?;
    let half = Vec3::new(thickness / 2.0, thickness / 2.0, 0.0);
    let section = rectangle(-half, half)?;
    let step = Sweep {
        place,
        borders: std::slice::from_ref(&section),
        path: std::slice::from_ref(curve),
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    sweep(shapes, &step)
}

/// The integral of `value(point, derivative)` along a curve, added up from 2000 small pieces with Gauss's rule of three
/// places. It only asks the curve where it is, so it is a second way beside the kernel's measuring of bodies.
fn along(curve: &Segment, value: &dyn Fn(Vec3, Vec3) -> f64) -> f64 {
    let step = (curve.end - curve.start) / 2000.0;
    let mut sum = 0.0;
    for piece in 0..2000 {
        for (share, weight) in [(0.112_701_665_379_258, 5.0), (0.5, 8.0), (0.887_298_334_620_742, 5.0)] {
            let t = curve.start + step * (f64::from(piece) + share);
            let way = match &curve.curve {
                Curve::Spline(spline) => spline.derivatives(t)[1],
                other => other.tangent(t).unwrap_or(Vec3::ZERO),
            };
            sum += weight / 18.0 * step * value(curve.curve.point(t), way);
        }
    }
    sum
}

/// How far the point that the curve misses most is from it, in millimetres.
fn miss(curve: &Segment, points: &[Vec3]) -> f64 {
    let span = curve.end - curve.start;
    let at = |t: f64| curve.curve.point(t);
    let away = |point: Vec3| {
        let near = |i: u32| (at(curve.start + span * f64::from(i) / 1000.0) - point).length();
        let best = (0..=1000).min_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap_or(0);
        // Close in on the nearest place between the two neighbours of the best one.
        let low = curve.start + span * f64::from(best.saturating_sub(1)) / 1000.0;
        let high = curve.start + span * f64::from((best + 1).min(1000)) / 1000.0;
        let (mut low, mut high) = (low, high);
        for _ in 0..100 {
            let third = (high - low) / 3.0;
            if (at(low + third) - point).length() < (at(high - third) - point).length() {
                high -= third;
            } else {
                low += third;
            }
        }
        (at(low) - point).length()
    };
    points.iter().map(|point| away(*point)).fold(0.0, f64::max)
}

/// The curve of degree 3 through all points with the given directions, as a piece that a sketch can hold.
fn through(points: &[Vec3], closed: bool, ways: &[Option<Vec3>]) -> Result<Segment> {
    let spline = Spline::through_with(points, closed, ways)?;
    let (start, end) = spline.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}
