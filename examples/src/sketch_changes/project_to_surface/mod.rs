// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curves of a sketch thrown onto a face.

mod ladybird;
mod lighthouse;
mod pendant;
mod sheet;

use crate::Example;
use crate::draw::wires;
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    view::Wire,
};
use std::sync::Arc;

pub(super) const ABOUT: &str = "Takes curves that were drawn flat, or freely in space, and brings them onto the faces of \
                                a body: straight in one direction, to the nearest place, or bent around it like paper.";

pub(super) const EXAMPLES: &[Example] = &[ladybird::EXAMPLE, lighthouse::EXAMPLE, pendant::EXAMPLE];

/// The curves of the answer, one after the other.
fn curves(wires: &[Wire]) -> Vec<Segment> {
    wires.iter().flat_map(|wire| &wire.pieces).map(|piece| piece.curve.clone()).collect()
}

/// A round cord that lies on a face and touches it along a curve. `out` is the direction away from the face at a place.
fn cord(shapes: &mut Shapes, curve: &Segment, size: f64, out: impl Fn(Vec3) -> Vec3) -> Result<Body> {
    let is_closed = (curve.start_point() - curve.end_point()).length() < 1e-6;
    let steps = (curve.length() / if is_closed { 0.6 } else { 1.2 }).ceil().max(8.0);
    let place = |step: u32| {
        let p = curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(step) / steps);
        p + out(p) * (size / 2.0 + 0.01)
    };
    if !is_closed {
        let middle = smooth(&(0..=steps as u32).map(place).collect::<Vec<_>>())?;
        return wires(shapes, [&middle], size);
    }
    let around = Spline::through_closed(&(0..steps as u32).map(place).collect::<Vec<_>>()).map_err(Error::refused)?;
    let (start, end) = around.domain();
    wires(shapes, [&Segment { curve: Curve::Spline(Arc::new(around)), start, end }], size)
}

/// A flat drawing, taken from the paper onto a plane in space.
fn onto(place: &Frame, flat: &[Segment]) -> Result<Vec<Segment>> {
    let place = Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
    flat.iter().map(|curve| curve.moved(&place).ok_or_else(|| Error::broken("a drawing without a plane"))).collect()
}

/// A flat drawing as thin wires that lie on a plane.
fn drawn(shapes: &mut Shapes, place: &Frame, flat: &[Segment], thickness: f64) -> Result<Body> {
    let above = Frame { origin: place.origin + place.z * (thickness / 2.0 + 0.05), ..*place };
    wires(shapes, &onto(&above, flat)?, thickness)
}

/// A smooth curve through points.
fn smooth(points: &[Vec3]) -> Result<Segment> {
    let curve = Spline::through(points, None, None).map_err(Error::refused)?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
}
