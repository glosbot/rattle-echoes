// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The figure of the tumbler toy: the spline of its head, its volume by numbers, and its face.

use super::tumbler::ROUND;
use crate::draw::at;
use crate::{Look, Stage};
use echoes_kernel::{
    Axis, Error, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    solid::{sphere, torus},
};
use std::f64::consts::PI;
use std::sync::Arc;

/// The control points of the spline from the widest part over the neck to the top of the head, as radius and height.
pub(super) fn head(tall: f64) -> Vec<Vec3> {
    let rise = |share: f64| ROUND + share * (tall - ROUND);
    vec![
        at(ROUND, ROUND),
        at(ROUND, rise(0.24)),
        at(17.0, rise(0.40)),
        at(29.0, rise(0.66)),
        at(27.0, rise(1.0)),
        at(0.0, rise(1.0)),
    ]
}

/// A cubic spline with these control points and even knots.
fn spline(points: &[Vec3]) -> Result<Segment> {
    let third = 1.0 / 3.0;
    let knots = vec![0.0, 0.0, 0.0, 0.0, third, 2.0 * third, 1.0, 1.0, 1.0, 1.0];
    let curve = Spline { degree: 3, knots, points: points.to_vec(), weights: Vec::new() };
    curve.check().map_err(Error::refused)?;
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start: 0.0, end: 1.0 })
}

/// The same curve in its three polynomial pieces, so that each becomes a face of its own.
pub(super) fn spans(points: &[Vec3]) -> Result<[Segment; 3]> {
    let whole = spline(points)?;
    let Curve::Spline(curve) = &whole.curve else { return Err(Error::broken("no spline")) };
    let piece = |number: u32| {
        let part = curve.piece(f64::from(number) / 3.0, f64::from(number + 1) / 3.0);
        let (start, end) = part.domain();
        Segment { curve: Curve::Spline(Arc::new(part)), start, end }
    };
    Ok([piece(0), piece(1), piece(2)])
}

/// Volume of the outer body and its first moment about the height of the centre of the bottom: a half ball, and the
/// integrals of π r² and π r² (z - R) along the spline, by Simpson's rule.
pub(super) fn outer(head: &[Vec3]) -> Result<(f64, f64)> {
    let curve = spline(head)?;
    let mut volume = 2.0 * PI * ROUND.powi(3) / 3.0;
    let mut moment = -PI * ROUND.powi(4) / 4.0;
    // Simpson's rule, with 600 steps along the spline.
    let steps = 600;
    for step in 0..=steps {
        let weight = if step == 0 || step == steps { 1.0 } else { f64::from(2 + 2 * (step % 2)) };
        let [point, way, _] = curve.curve.derivatives(f64::from(step) / f64::from(steps));
        let slice = PI * point.x * point.x * way.y * weight / f64::from(3 * steps);
        volume += slice;
        moment += slice * (point.y - ROUND);
    }
    Ok((volume, moment))
}

/// Eyes, a nose and a scarf for the whole toy.
pub(super) fn dress(stage: &mut Stage, head: &[Vec3], place: &Matrix) -> Result<()> {
    let curve = spline(head)?;
    let shapes = &mut stage.shapes;
    // A point of the surface at this parameter of the spline and this angle from the front.
    let on = |t: f64, angle: f64| {
        let point = curve.curve.derivatives(t)[0];
        place.point(Vec3::new(point.x * angle.sin(), -point.x * angle.cos(), point.y))
    };
    let eyes = [sphere(shapes, on(0.72, -0.05), 3.6)?, sphere(shapes, on(0.72, 0.65), 3.6)?];
    let nose = sphere(shapes, on(0.62, 0.3), 4.2)?;
    let neck = (0..=200).map(|i| curve.curve.derivatives(f64::from(i) / 300.0)[0]).min_by(|a, b| a.x.total_cmp(&b.x));
    let neck = neck.ok_or_else(|| Error::broken("no neck"))?;
    let around = Axis { origin: place.point(Vec3::Z * neck.y), direction: Vec3::Z };
    let scarf = torus(shapes, &around, neck.x + 2.0, 3.5)?;
    stage.show("Eyes", Look::Black, crate::draw::together(&eyes)?)?;
    stage.show("Nose", Look::Yellow, nose)?;
    stage.show("Scarf", Look::White, scarf)
}
