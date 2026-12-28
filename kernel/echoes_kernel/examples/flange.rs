// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A flange with a neck and six holes: `cargo run --example flange`.

use echoes_kernel::{
    Axis, Body, Error, Result, Shapes, Topology, Vec3,
    curve::Curve,
    edge::{Bevel, BevelSize, Radius, Rounding, chamfer, fillet},
    moved,
    pattern::circle,
    solid::{End, cone},
    topology,
};
use std::f64::consts::TAU;

/// Radius and height of the disc, and of the neck on it, measured from the plane z = 0.
pub const DISC: (f64, f64) = (45.0, 10.0);
pub const NECK: (f64, f64) = (22.0, 35.0);
/// The radius of the hole through both.
pub const BORE: f64 = 14.0;
/// How many holes are around it, how far from the axis, and the radius of each.
pub const HOLES: (u32, f64, f64) = (6, 34.0, 4.0);
/// The radius of the corner between disc and neck, and how much is taken from their upper rims.
pub const ROUND: f64 = 6.0;
pub const BEVEL: f64 = 1.5;

/// An upright round bar around the point (x, 0).
fn bar(shapes: &mut Shapes, x: f64, radius: f64, low: f64, high: f64) -> Result<Body> {
    let end = |z: f64| End { centre: Vec3::new(x, 0.0, z), radius };
    cone(shapes, end(low), end(high))
}

/// The number of the edge that is a circle around the z axis, with this radius at this height.
fn rim(faces: &Topology, radius: f64, height: f64) -> Result<u32> {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let fits = |curve: &Curve| match curve {
        Curve::Circle { frame, radius: r } => near(*r, radius) && (frame.origin - Vec3::Z * height).length() < 1e-6,
        _ => false,
    };
    let found = faces.edges.iter().position(|edge| fits(&edge.curve.curve));
    found.map(|number| number as u32).ok_or(Error::broken("the flange has no such rim"))
}

/// The flange after each step, standing on the plane z = 0: two bars joined, holes cut, corner rounded, rims bevelled.
pub fn steps(shapes: &mut Shapes) -> Result<[Body; 4]> {
    let disc = bar(shapes, 0.0, DISC.0, 0.0, DISC.1)?;
    let neck = bar(shapes, 0.0, NECK.0, 0.0, NECK.1)?;
    let joined = echoes_kernel::join(shapes, &[&disc, &neck])?;

    let mut tools = vec![bar(shapes, 0.0, BORE, -1.0, NECK.1 + 1.0)?];
    let pin = bar(shapes, HOLES.1, HOLES.2, -1.0, DISC.1 + 1.0)?;
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    for place in circle(&axis, HOLES.0, TAU, false)? {
        tools.push(moved(shapes, &pin, &place)?);
    }
    let cut = echoes_kernel::cut(shapes, &joined, &tools.iter().collect::<Vec<_>>())?;

    let faces = topology(shapes, &cut)?;
    let corner = Rounding { edges: vec![rim(&faces, NECK.0, DISC.1)?], radius: Radius::Constant(ROUND), smooth: false };
    let rounded = fillet(shapes, &cut, &faces, &[corner], false)?;

    let faces = topology(shapes, &rounded)?;
    let edges = vec![rim(&faces, DISC.0, DISC.1)?, rim(&faces, NECK.0, NECK.1)?];
    let bevelled = chamfer(shapes, &rounded, &faces, &[Bevel { edges, size: BevelSize::Equal(BEVEL) }])?;
    Ok([joined, cut, rounded, bevelled])
}

/// The flange, finished.
pub fn flange(shapes: &mut Shapes) -> Result<Body> {
    let [.., finished] = steps(shapes)?;
    Ok(finished)
}

fn main() -> Result<()> {
    let mut shapes = Shapes::default();
    let flange = flange(&mut shapes)?;
    let size = echoes_kernel::measure(&shapes, &flange)?;
    println!("{} faces, {:.3} mm³ of material", topology(&shapes, &flange)?.faces.len(), size.volume);
    Ok(())
}
