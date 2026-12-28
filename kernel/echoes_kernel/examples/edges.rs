// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A block with four rounded edges and a bevel around its top: `cargo run --example edges`.

use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::Curve,
    edge::{Bevel, BevelSize, Radius, Rounding, chamfer, fillet, tangent_chain},
    solid::cuboid,
    topology,
};

/// The sides of the block, from its middle at the origin.
pub const SIZE: Vec3 = Vec3::new(40.0, 30.0, 10.0);
/// The radius of its upright edges, and how much the bevel takes from both of its faces.
pub const ROUND: f64 = 5.0;
pub const BEVEL: f64 = 1.0;

/// The block.
pub fn block(shapes: &mut Shapes) -> Result<Body> {
    let block = cuboid(shapes, &Frame::WORLD, SIZE)?;

    // Edges are found by what they are: here the lines along z.
    let faces = topology(shapes, &block)?;
    let upright = |curve: &Curve| matches!(curve, Curve::Line { direction, .. } if direction.z.abs() > 0.5);
    let edges = (0..).zip(&faces.edges).filter(|(_, edge)| upright(&edge.curve.curve)).map(|(number, _)| number);
    let rounding = Rounding { edges: edges.collect(), radius: Radius::Constant(ROUND), smooth: false };
    let block = fillet(shapes, &block, &faces, &[rounding], false)?;

    // The body has new edges now. One edge of the top is enough: the others go on from it without a corner.
    let faces = topology(shapes, &block)?;
    let top = |p: Vec3| (p.z - SIZE.z / 2.0).abs() < 1e-6;
    let first = faces.edges.iter().position(|edge| top(edge.curve.start_point()) && top(edge.curve.end_point()));
    let first = first.ok_or(Error::broken("the block has no top"))?;
    let edges = tangent_chain(shapes, &faces, &[first as u32])?;
    chamfer(shapes, &block, &faces, &[Bevel { edges, size: BevelSize::Equal(BEVEL) }])
}

fn main() -> Result<()> {
    let mut shapes = Shapes::default();
    let block = block(&mut shapes)?;
    let volume = echoes_kernel::measure(&shapes, &block)?.volume;
    println!("{} faces, {volume:.4} mm³", topology(&shapes, &block)?.faces.len());
    Ok(())
}
