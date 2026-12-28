// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A cup, turned from its cross-section: `cargo run --example cup`.

use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    solid::{Revolve, revolve},
};
use std::f64::consts::TAU;

/// Half of the cross-section, as x = distance from the axis and y = height, counter-clockwise. The wall leans outwards.
const HALF: [(f64, f64); 6] = [(0.0, 0.0), (30.0, 0.0), (40.0, 90.0), (37.0, 90.0), (27.0, 4.0), (0.0, 4.0)];

/// A straight piece from one point to another. The parameter of a line counts millimetres.
fn line(from: (f64, f64), to: (f64, f64)) -> Result<Segment> {
    let from = Vec3::new(from.0, from.1, 0.0);
    let way = Vec3::new(to.0, to.1, 0.0) - from;
    let direction = way.unit().ok_or(Error::refused("two corners in one place"))?;
    Ok(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() })
}

/// The cup, standing on the plane z = 0.
pub fn cup(shapes: &mut Shapes) -> Result<Body> {
    let mut border = Vec::new();
    for (number, &from) in HALF.iter().enumerate() {
        border.push((number as u32, line(from, HALF[(number + 1) % HALF.len()])?));
    }
    // The cross-section stands upright: its y is the z of space.
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place, borders: &[border], axis, start: 0.0, end: TAU, solid: true })
}

fn main() -> Result<()> {
    let mut shapes = Shapes::default();
    let cup = cup(&mut shapes)?;
    let size = echoes_kernel::measure(&shapes, &cup)?;
    println!("{} faces, {:.3} mm³ of material", echoes_kernel::topology(&shapes, &cup)?.faces.len(), size.volume);
    Ok(())
}
