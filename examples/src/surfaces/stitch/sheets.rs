// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Flat sheets and moved copies, which all designs here need.

use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    file::faces::Piece,
    moved,
    surface::{Surface, stitch_pieces},
};

/// A flat sheet in a plane. The outline and the holes are drawn in the coordinates of that plane; its front looks
/// along the z of the plane.
pub(super) fn flat(shapes: &mut Shapes, place: Frame, outline: &[Segment], holes: &[Vec<Segment>]) -> Result<Body> {
    let piece = Piece::outlined(Surface::Plane { frame: place }, outline, holes)?;
    let mut made = stitch_pieces(shapes, &[piece], 1e-6, false)?;
    Ok(made.bodies.remove(0))
}

/// A flat sheet by its corners in space, which run counter-clockwise seen from its front.
pub(super) fn plate(shapes: &mut Shapes, corners: &[Vec3]) -> Result<Body> {
    let along = corners[1] - corners[0];
    let normal = along.cross(corners[2] - corners[0]);
    let place = Frame::new(corners[0], normal, along).ok_or(Error::argument("corners in a line"))?;
    let flat_corners: Vec<Vec3> = corners
        .iter()
        .map(|p| Vec3::new((*p - place.origin).dot(place.x), (*p - place.origin).dot(place.y), 0.0))
        .collect();
    let outline: Vec<Segment> = crate::draw::polygon(&flat_corners)?.into_iter().map(|(_, side)| side).collect();
    flat(shapes, place, &outline, &[])
}

pub(super) fn shifted(shapes: &mut Shapes, body: &Body, by: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
