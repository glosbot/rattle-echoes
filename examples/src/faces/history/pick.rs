// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the designs about faces need again and again: finding faces by a rule, and showing some of them alone.

use echoes_kernel::{Body, Error, Result, Shapes, Topology, Vec3, face::open_face, surface::Surface};

/// What one asks about a face: its centre, the direction in which it looks out of the body, and its surface.
pub(in crate::faces) struct Seen<'a> {
    pub centre: Vec3,
    /// At the place of the surface that is nearest to the centre.
    pub out: Vec3,
    pub surface: &'a Surface,
}

impl Seen<'_> {
    pub(in crate::faces) fn is_flat(&self) -> bool {
        matches!(self.surface, Surface::Plane { .. })
    }

    /// Whether it is flat and looks in this direction.
    pub(in crate::faces) fn looks(&self, direction: Vec3) -> bool {
        self.is_flat() && self.out.dot(direction) > 0.999_999
    }

    /// Whether it is a round wall with this radius.
    pub(in crate::faces) fn is_wall(&self, wanted: f64) -> bool {
        matches!(self.surface, Surface::Cylinder { radius, .. } if (radius - wanted).abs() < 1e-6)
    }
}

/// The numbers of the faces that fit a rule. Refused when none does, because then the rule is wrong.
pub(in crate::faces) fn chosen(shapes: &Shapes, topology: &Topology, fits: impl Fn(&Seen) -> bool) -> Result<Vec<u32>> {
    let own = |face: &echoes_kernel::Face| {
        let surface = &shapes.surfaces[face.surface as usize];
        let foot = surface.nearest(face.centre);
        let normal = surface.normal(foot.u, foot.v).unwrap_or(Vec3::ZERO);
        fits(&Seen { centre: face.centre, out: if face.reversed { -normal } else { normal }, surface })
    };
    let found: Vec<u32> = (0..).zip(&topology.faces).filter(|(_, face)| own(face)).map(|(number, _)| number).collect();
    if found.is_empty() { Err(Error::argument("no face fits the rule")) } else { Ok(found) }
}

/// These faces of a body alone, as a surface body.
pub(in crate::faces) fn only(body: &Body, topology: &Topology, faces: &[u32]) -> Result<Body> {
    let others: Vec<u32> = (0..topology.faces.len() as u32).filter(|face| !faces.contains(face)).collect();
    if others.is_empty() {
        return Ok(Body { mesh: body.mesh.clone(), solid: false });
    }
    open_face(body, topology, &others)
}

/// The area of these faces together.
pub(in crate::faces) fn area(topology: &Topology, faces: &[u32]) -> f64 {
    faces.iter().map(|face| topology.faces[*face as usize].area).sum()
}
