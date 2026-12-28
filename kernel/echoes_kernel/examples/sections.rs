// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A bored block: the areas that a plane cuts out of it, its shadow, and a circle thrown onto it:
//! `cargo run --example sections`.

use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3, area,
    curve::{Curve, Segment},
    solid::{End, cone, cuboid},
    topology,
    view::{self, Look, Throw, project_on, section, shadow},
};
use std::f64::consts::TAU;

/// 60 x 40 x 20 mm around the origin, with an upright bore of 10 mm.
pub fn bored(shapes: &mut Shapes) -> Result<Body> {
    let block = cuboid(shapes, &Frame::WORLD, Vec3::new(60.0, 40.0, 20.0))?;
    let [low, high] = [-20.0, 20.0].map(|z| End { centre: Vec3::Z * z, radius: 5.0 });
    let bore = cone(shapes, low, high)?;
    echoes_kernel::cut(shapes, &block, &[&bore])
}

/// The size of the level cut in the middle, that of the shadow in light from straight above, and how much of a circle
/// with a radius of 5 mm around the edge of the bore comes to lie on the body, on its top, its bottom and in the bore.
pub fn numbers() -> Result<[f64; 3]> {
    let mut shapes = Shapes::default();
    let body = bored(&mut shapes)?;
    let faces = topology(&shapes, &body)?;
    let cut = section(&shapes, &body, &Frame::WORLD)?;
    let dark = shadow(&shapes, &body, &faces, Look::Along(-Vec3::Z), &Frame::WORLD)?;
    let place = Frame { origin: Vec3::new(5.0, 0.0, 50.0), ..Frame::WORLD };
    let circle = Segment { curve: Curve::Circle { frame: place, radius: 5.0 }, start: 0.0, end: TAU };
    let thrown = project_on(&shapes, (&body, &faces), None, &[circle], Throw::Along(-Vec3::Z))?;
    let size = |areas: &[area::Area]| areas.iter().map(|area| area.size).sum();
    Ok([size(&cut), size(&dark), thrown.wires.iter().map(view::Wire::length).sum()])
}

fn main() -> Result<()> {
    let [cut, dark, thrown] = numbers()?;
    println!("the cut {cut:.3} mm², the shadow {dark:.3} mm², the thrown circle {thrown:.3} mm");
    Ok(())
}
