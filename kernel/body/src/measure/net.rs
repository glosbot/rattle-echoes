// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How the triangles of a body hang together: faces, and the borders between them.

use super::check::{NONE, check, closed, ends, neighbours, pieces};
use super::ground::Ground;
use crate::{Body, Mesh, Shapes};
use num::{Error, Result, Vec3};

pub(crate) struct Net<'a> {
    pub mesh: &'a Mesh,
    pub shapes: &'a Shapes,
    /// For each side the other one on the same edge, or `NONE`. Side `3 * t + k` leaves corner k of triangle t.
    pub across: Vec<u32>,
    /// The face of each triangle. Faces count in the order of their first triangles, so their numbers depend on the
    /// body alone and not on the numbers of the surfaces.
    pub face_of: Vec<u32>,
    /// The first triangle of each face.
    pub first: Vec<u32>,
    /// The surface under each face.
    pub grounds: Vec<Ground<'a>>,
}

impl<'a> Net<'a> {
    pub fn new(shapes: &'a Shapes, body: &'a Body) -> Result<Net<'a>> {
        let mesh = &body.mesh;
        check(mesh)?;
        if let Some(number) = mesh.surfaces.iter().find(|number| shapes.surfaces.len() <= **number as usize) {
            return Err(Error::broken(format!("the body names surface {number}, which the design does not have")));
        }
        let across = neighbours(mesh)?;
        if body.solid {
            closed(mesh, &across)?;
        }
        let surface = |triangle: u32| mesh.surfaces[triangle as usize];
        let (face_of, first) = pieces(&across, |a, b| surface(a) == surface(b));
        let grounds = first.iter().map(|&triangle| Ground::new(&shapes.surfaces[surface(triangle) as usize])).collect();
        Ok(Net { mesh, shapes, across, face_of, first, grounds })
    }

    pub fn ground(&self, face: u32) -> &Ground<'a> {
        &self.grounds[face as usize]
    }

    /// The number of its surface in `Shapes`.
    pub fn number(&self, face: u32) -> u32 {
        self.mesh.surfaces[self.first[face as usize] as usize]
    }

    /// The face of the triangle to which a side belongs.
    pub fn face(&self, side: u32) -> u32 {
        self.face_of[(side / 3) as usize]
    }

    /// The face on the other side, `None` at a free border.
    pub fn beyond(&self, side: u32) -> Option<u32> {
        let other = self.across[side as usize];
        (other != NONE).then(|| self.face(other))
    }

    pub fn is_border(&self, side: u32) -> bool {
        self.beyond(side) != Some(self.face(side))
    }

    pub fn from(&self, side: u32) -> u32 {
        ends(self.mesh, side).0
    }

    pub fn to(&self, side: u32) -> u32 {
        ends(self.mesh, side).1
    }

    pub fn point(&self, point: u32) -> Vec3 {
        self.mesh.points[point as usize]
    }

    /// The closed borders of every face as rows of sides, with the face on the left, seen from outside. Each begins
    /// with its smallest side.
    pub fn loops(&self) -> Vec<Vec<Vec<u32>>> {
        let after = |side: u32| if side % 3 == 2 { side - 2 } else { side + 1 };
        let mut loops = vec![Vec::new(); self.first.len()];
        let mut seen = vec![false; self.across.len()];
        for start in 0..self.across.len() as u32 {
            if seen[start as usize] || !self.is_border(start) {
                continue;
            }
            let mut sides = Vec::new();
            let mut side = start;
            while !seen[side as usize] {
                seen[side as usize] = true;
                sides.push(side);
                // Around the end point, through the triangles of this face, to its next border.
                side = after(side);
                while !self.is_border(side) {
                    side = after(self.across[side as usize]);
                }
            }
            loops[self.face(start) as usize].push(sides);
        }
        loops
    }
}
