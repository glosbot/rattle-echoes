// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Join, cut and intersect flat areas.

mod door_key;
mod head_gasket;
mod jigsaw;

use crate::Example;
use crate::draw::border;
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment, Spline},
    sketch::Border,
};
use std::f64::consts::TAU;
use std::sync::Arc;

pub(super) const ABOUT: &str = "Makes new flat areas from closed outlines: everything they cover together, what one \
                                group covers and another does not, or what both cover. The outlines may be made of \
                                lines, arcs, ellipses and splines and may cross as they like.";

pub(super) const EXAMPLES: &[Example] = &[door_key::EXAMPLE, jigsaw::EXAMPLE, head_gasket::EXAMPLE];

/// A closed smooth curve through the points, counter-clockwise when the points are.
fn spline_loop(points: &[Vec3]) -> Result<Border> {
    let curve = Spline::through_closed(points).map_err(Error::argument)?;
    let (start, end) = curve.domain();
    Ok(border([Segment { curve: Curve::Spline(Arc::new(curve)), start, end }]))
}

/// A whole ellipse, counter-clockwise. `axis` is the way of its larger radius.
fn ellipse_loop(centre: Vec3, axis: Vec3, major: f64, minor: f64) -> Result<Border> {
    let frame = Frame::new(centre, Vec3::Z, axis).ok_or_else(|| Error::argument("an ellipse without an axis"))?;
    Ok(border([Segment { curve: Curve::Ellipse { frame, major, minor }, start: 0.0, end: TAU }]))
}

/// A plane that stands upright and faces the front: its x runs to the right, its y upwards.
fn upright(x: f64, depth: f64, z: f64) -> Frame {
    Frame { origin: Vec3::new(x, depth, z), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}
