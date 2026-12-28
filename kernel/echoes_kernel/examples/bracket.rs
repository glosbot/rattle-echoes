// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! An angle bracket with four holes, as a STEP file: `cargo run --example bracket` writes bracket.step.

use echoes_kernel::{
    Body, Error, Frame, Shapes, Vec3,
    edge::{Radius, Rounding, fillet},
    file::{self, Item, Part, Scene, step::Header},
    solid::{End, cone, cuboid},
    topology,
};

/// How thick both plates are, in millimetres.
pub const THICK: f64 = 4.0;

/// A foot that lies on the plane z = 0, and a wall that stands on one end of it.
pub fn bracket(shapes: &mut Shapes) -> echoes_kernel::Result<Body> {
    // Two plates, each given by its middle and its three sides, become one body.
    let at = |x, y, z| Frame { origin: Vec3::new(x, y, z), ..Frame::WORLD };
    let foot = cuboid(shapes, &at(20.0, 0.0, THICK / 2.0), Vec3::new(40.0, 30.0, THICK))?;
    let wall = cuboid(shapes, &at(THICK / 2.0, 0.0, 20.0), Vec3::new(THICK, 30.0, 40.0))?;
    let solid = echoes_kernel::join(shapes, &[&foot, &wall])?;

    // Two holes in each plate: round bars that reach out on both sides, cut away together.
    let end = |x, y, z| End { centre: Vec3::new(x, y, z), radius: 2.5 };
    let mut bars = Vec::new();
    for y in [-8.0, 8.0] {
        bars.push(cone(shapes, end(28.0, y, -1.0), end(28.0, y, THICK + 1.0))?);
        bars.push(cone(shapes, end(-1.0, y, 28.0), end(THICK + 1.0, y, 28.0))?);
    }
    let solid = echoes_kernel::cut(shapes, &solid, &bars.iter().collect::<Vec<_>>())?;

    // The inner corner gets a rounding. An edge is found by where it lies.
    let faces = topology(shapes, &solid)?;
    let inside = |p: Vec3| (p.x - THICK).abs() < 1e-6 && (p.z - THICK).abs() < 1e-6;
    let corner = faces.edges.iter().position(|edge| inside(edge.curve.start_point()) && inside(edge.curve.end_point()));
    let corner = corner.ok_or(Error::broken("the bracket has no inner corner"))?;
    let rounding = Rounding { edges: vec![corner as u32], radius: Radius::Constant(3.0), smooth: false };
    fillet(shapes, &solid, &faces, &[rounding], false)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut shapes = Shapes::default();
    let bracket = bracket(&mut shapes)?;
    println!(
        "{} faces, {:.3} mm³",
        topology(&shapes, &bracket)?.faces.len(),
        echoes_kernel::measure(&shapes, &bracket)?.volume
    );

    let scene = Scene {
        name: "bracket",
        program: "example",
        shapes: &shapes,
        looks: vec![],
        parts: vec![Part { name: "bracket", body: &bracket, look: None, faces: vec![] }],
        items: vec![Item { name: "bracket", part: 0, place: None }],
    };
    let made = file::step::model(&scene)?;
    std::fs::write("bracket.step", file::step::write(&made.model, &Header::default())?)?;
    Ok(())
}
