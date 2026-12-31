// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Hollow out.

mod bottle;
mod float;
mod phone_case;
mod planter;
mod post_caps;
mod stone_lamp;

use crate::Example;
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Topology, Vec3, cut,
    sketch::Border,
    solid::{Revolve, cuboid, revolve},
    topology,
};
use std::f64::consts::TAU;

pub(super) const ABOUT: &str = "Turns a solid into walls of a thickness that you choose. The faces that you take away \
                                become openings; without any, the body gets a closed cavity.";

pub(super) const EXAMPLES: &[Example] =
    &[bottle::EXAMPLE, float::EXAMPLE, phone_case::EXAMPLE, planter::EXAMPLE, stone_lamp::EXAMPLE, post_caps::EXAMPLE];

/// The numbers of the faces whose centre this function chooses.
fn faces(parts: &Topology, choose: impl Fn(Vec3) -> bool) -> Vec<u32> {
    (0..).zip(&parts.faces).filter(|(_, face)| choose(face.centre)).map(|(number, _)| number).collect()
}

/// The topology of a body, and then the numbers of the faces that this function chooses by their centre.
fn chosen(shapes: &Shapes, body: &Body, choose: impl Fn(Vec3) -> bool) -> Result<(Topology, Vec<u32>)> {
    let parts = topology(shapes, body)?;
    let numbers = faces(&parts, choose);
    Ok((parts, numbers))
}

/// An outline in the upright plane through the axis, x as radius and y as height, turned all around.
fn turned(shapes: &mut Shapes, outline: Border) -> Result<Body> {
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place, borders: &[outline], axis, start: 0.0, end: TAU, solid: true };
    revolve(shapes, &step)
}

/// The back half of a body, so that one looks into it: all with y below 0 is cut away.
fn back_half(shapes: &mut Shapes, body: &Body) -> Result<Body> {
    let size = Vec3::new(400.0, 200.0, 400.0);
    let front = cuboid(shapes, &Frame { origin: Vec3::new(0.0, -100.0, 0.0), ..Frame::WORLD }, size)?;
    cut(shapes, body, &[&front])
}
