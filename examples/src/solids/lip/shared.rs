// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the three designs of this folder need: the rim of a half, the volume of a lip, and an enlarged cut.

use crate::draw::block;
use echoes_kernel::{
    Body, Error, Matrix, Result, Shapes, Topology, Vec3, intersect, moved,
    plastic::{Lip, groove, lip},
    surface::Surface,
    topology,
};
use std::f64::consts::PI;

/// The flat face of a body that lies level at this height: its rim.
fn rim(shapes: &Shapes, body: &Body, height: f64) -> Result<(Topology, u32)> {
    let parts = topology(shapes, body)?;
    let found = parts.faces.iter().position(|face| {
        let level = matches!(shapes.surfaces.get(face.surface as usize),
            Some(Surface::Plane { frame }) if frame.z.z.abs() > 0.9);
        level && (face.centre.z - height).abs() < 1e-6
    });
    let face = found.ok_or_else(|| Error::broken("the half has no rim at this height"))?;
    Ok((parts, face as u32))
}

/// The body with a lip on its rim at this height.
pub(super) fn with_lip(shapes: &mut Shapes, body: &Body, height: f64, own: &Lip) -> Result<Body> {
    let (parts, face) = rim(shapes, body, height)?;
    lip(shapes, body, &parts, face, own)
}

/// The body with the groove for that lip in its rim at this height, with room beside and above the lip.
pub(super) fn with_groove(shapes: &mut Shapes, body: &Body, height: f64, own: &Lip, room: [f64; 2]) -> Result<Body> {
    let (parts, face) = rim(shapes, body, height)?;
    groove(shapes, body, &parts, face, own, room)
}

/// A rectangle with round corners as numbers: its two sides and the radius of its corners.
#[derive(Clone, Copy)]
pub(super) struct Round(pub f64, pub f64, pub f64);

impl Round {
    /// The area when every side is moved out by so many millimetres.
    pub(super) fn grown(self, by: f64) -> f64 {
        let Round(a, b, r) = self;
        (a + 2.0 * by) * (b + 2.0 * by) - (4.0 - PI) * (r + by) * (r + by)
    }
}

/// The volume of a strip of this width and height along a border, moving out from it (`way` 1) or in (-1). Its free
/// side leans by `draft`, so it is narrower at the top. The area changes as a square of the height, which Simpson's rule
/// adds up exactly.
pub(super) fn strip_volume(border: Round, way: f64, width: f64, height: f64, draft: f64) -> f64 {
    let area = |z: f64| (border.grown(way * (width - z * draft.tan())) - border.grown(0.0)).abs();
    height / 6.0 * (area(0.0) + 4.0 * area(height / 2.0) + area(height))
}

/// The volume that two bodies both fill; 0 when they only touch or are apart.
pub(super) fn shared_volume(shapes: &Shapes, one: &Body, other: &Body) -> Result<f64> {
    let both = intersect(shapes, one, other)?;
    Ok(if both.mesh.triangles.is_empty() { 0.0 } else { echoes_kernel::measure(shapes, &both)?.volume })
}

/// A small piece of some bodies, cut out by a box and made larger, so that one can see how they fit. The piece has to be
/// flat all over: a curved face cannot be made many times larger.
pub(super) fn enlarged(
    shapes: &mut Shapes,
    bodies: &[&Body],
    [low, high]: [Vec3; 2],
    scale: f64,
    to: Vec3,
) -> Result<Vec<Body>> {
    let window = block(shapes, low, high)?;
    let foot = Vec3::new((low.x + high.x) / 2.0, (low.y + high.y) / 2.0, low.z);
    let larger = Matrix { x: Vec3::X * scale, y: Vec3::Y * scale, z: Vec3::Z * scale, origin: to - foot * scale };
    bodies
        .iter()
        .map(|body| {
            let piece = intersect(shapes, body, &window)?;
            moved(shapes, &piece, &larger)
        })
        .collect()
}
