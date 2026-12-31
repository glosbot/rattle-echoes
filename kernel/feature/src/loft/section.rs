// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use body::{Body, Shapes, topology};
use geom::{Frame, Surface};
use num::{Error, Matrix, Result, Vec3};
use sketch::Border;

/// A flat face as an outline for a loft.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceSection {
    /// The plane of the face; z points out of the body.
    pub place: Frame,
    /// Its borders in that plane, the outer one first.
    pub borders: Vec<Border>,
}

/// The borders of a flat face, so that a loft can begin or end there. `face` is its number in `topology`. Bent faces
/// are refused: a section lies in a plane.
pub fn face_section(shapes: &Shapes, body: &Body, face: usize) -> Result<FaceSection> {
    if body.mesh.surfaces.iter().any(|surface| *surface as usize >= shapes.surfaces.len()) {
        return Err(Error::argument("the body names a surface that the table does not have"));
    }
    let topology = topology(shapes, body)?;
    let found = topology.faces.get(face);
    let found = found.ok_or_else(|| Error::argument(format!("the body has no face {face}")))?;
    let Some(Surface::Plane { frame }) = shapes.surfaces.get(found.surface as usize) else {
        return Err(Error::refused("only a flat face can be the section of a loft"));
    };
    let place = if found.reversed { Frame { y: -frame.y, z: -frame.z, ..*frame } } else { *frame };
    // The coordinates in that plane
    let row = |of: fn(Vec3) -> f64| Vec3::new(of(place.x), of(place.y), of(place.z));
    let origin = place.local(Vec3::ZERO);
    let flat = Matrix { x: row(|v| v.x), y: row(|v| v.y), z: row(|v| v.z), origin };
    let mut borders = Vec::new();
    for ring in &found.loops {
        let mut border: Border = Vec::new();
        for (number, back) in &ring.edges {
            let edge = &topology.edges[*number as usize].curve;
            let edge = if *back { edge.reversed() } else { edge.clone() };
            let edge = edge.moved(&flat).ok_or_else(|| Error::broken("an edge does not follow its face"))?;
            border.push((border.len() as u32, edge));
        }
        borders.push(border);
    }
    Ok(FaceSection { place, borders })
}
