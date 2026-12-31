// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Work on NURBS curves and surfaces.

mod bonnet;
mod camshaft;
mod steering_wheel;
mod vase;
mod wing;

use crate::Example;
use crate::draw::{dots, rod, together};
use echoes_kernel::{
    Body, Mesh, Result, Shapes, Vec3,
    surface::{SplineSurface, Surface},
};
use std::sync::Arc;

pub(super) const ABOUT: &str = "Works on the points that pull a curve or a surface: adds knots or a higher degree without \
                                changing the shape, cuts, turns around, joins and splits into Bezier pieces, or takes \
                                knots out within a tolerance.";

pub(super) const EXAMPLES: &[Example] =
    &[bonnet::EXAMPLE, vase::EXAMPLE, camshaft::EXAMPLE, wing::EXAMPLE, steering_wheel::EXAMPLE];

/// The net of control points as beads and thin rods between neighbours. `rows` is how many points lie in a row; a curve
/// has all of them in one row. The rods end before the beads, so that nothing touches.
fn net(shapes: &mut Shapes, points: &[Vec3], rows: usize, bead: f64, wire: f64) -> Result<Body> {
    let mut all = vec![dots(shapes, points, bead)?];
    let gap = bead / 2.0 + wire / 2.0;
    for (number, from) in points.iter().enumerate() {
        let along = (number % rows + 1 < rows).then(|| points[number + 1]);
        let across = points.get(number + rows).copied();
        for to in [along, across].into_iter().flatten() {
            let Some(way) = (to - *from).unit() else { continue };
            if (to - *from).length() > 2.0 * gap + wire {
                all.push(rod(shapes, *from + way * gap, to - way * gap, wire / 2.0)?);
            }
        }
    }
    together(&all)
}

/// A whole spline surface as a surface body, its facets within `near` millimetres.
fn sheet(shapes: &mut Shapes, surface: SplineSurface, near: f64) -> Result<Body> {
    let (u, v) = (surface.domain_u(), surface.domain_v());
    let surface = Surface::Spline(Arc::new(surface));
    let patch = surface.facets(u, v, near, (&[], &[]))?;
    let number = shapes.surfaces.len() as u32;
    shapes.surfaces.push(surface);
    let surfaces = vec![number; patch.triangles.len()];
    Ok(Body { mesh: Mesh { points: patch.points, triangles: patch.triangles, surfaces }, solid: false })
}
