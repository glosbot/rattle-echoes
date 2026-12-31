// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Outline of a body turned around an axis.

use crate::Example;
use crate::draw::{together, wires};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    moved,
    sketch::spun_profile,
    solid::{Revolve, revolve},
    topology,
};

mod crankshaft;
mod robot_room;
mod stirrer;

pub(super) const ABOUT: &str = "The largest outline of a body that turns around an axis: at every height the greatest \
                                distance from it. Turned back around the axis it is the smallest blank for a lathe, or \
                                the room that a turning part needs.";

pub(super) const EXAMPLES: &[Example] = &[crankshaft::EXAMPLE, stirrer::EXAMPLE, robot_room::EXAMPLE];

/// The outlines of a body around an axis, exact where the curves have names.
fn outlines(shapes: &Shapes, body: &Body, axis: &Axis) -> Result<Vec<Vec<Segment>>> {
    spun_profile(shapes, body, &topology(shapes, body)?, axis, 1e-6)
}

/// The place of the plane of the outlines: x runs along the axis, y points `side`, which is square to it.
fn plane(axis: &Axis, side: Vec3) -> Frame {
    Frame { origin: axis.origin, x: axis.direction, y: side, z: axis.direction.cross(side) }
}

/// Outlines turned around their axis, from one angle to another in degrees, counted from the plane towards `side`.
fn turned(shapes: &mut Shapes, outlines: &[Vec<Segment>], axis: &Axis, side: Vec3, from: f64, to: f64) -> Result<Body> {
    let mut bodies = Vec::new();
    for outline in outlines {
        let (start, end) = (outline[0].start_point(), outline[outline.len() - 1].end_point());
        let back = Curve::Line { origin: end, direction: -Vec3::X };
        let back = Segment { curve: back, start: 0.0, end: end.x - start.x };
        // The outer border of an area runs counter-clockwise, so it goes backwards
        let pieces = outline.iter().cloned().chain([back]).rev().map(|piece| piece.reversed());
        let borders = [(0..).zip(pieces).collect()];
        let (start, end) = (from.to_radians(), to.to_radians());
        let step = Revolve { place: plane(axis, side), borders: &borders, axis: *axis, start, end, solid: true };
        bodies.push(revolve(shapes, &step)?);
    }
    together(&bodies)
}

/// The outlines as thin wires in the half plane from the axis towards `side`.
fn drawn(shapes: &mut Shapes, outlines: &[Vec<Segment>], axis: &Axis, side: Vec3, thickness: f64) -> Result<Body> {
    let lines = wires(shapes, outlines.iter().flatten(), thickness)?;
    let place = plane(axis, side);
    moved(shapes, &lines, &Matrix { origin: place.origin, x: place.x, y: place.y, z: place.z })
}
