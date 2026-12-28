// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which triangles of a body are on which surface, so that the work on one face need not look at the whole body.

use crate::Mesh;
use std::collections::BTreeMap;

pub struct Faces(BTreeMap<u32, Vec<u32>>);

impl Faces {
    pub fn new(mesh: &Mesh) -> Faces {
        let mut found: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (i, &surface) in mesh.surfaces.iter().enumerate() {
            found.entry(surface).or_default().push(i as u32);
        }
        Faces(found)
    }

    /// The numbers of the triangles on a surface, in their order.
    pub fn triangles(&self, surface: u32) -> &[u32] {
        self.0.get(&surface).map_or(&[], Vec::as_slice)
    }

    /// The corners of the triangles on a surface, in their order.
    pub fn corners(&self, mesh: &Mesh, surface: u32) -> Vec<u32> {
        let mut corners: Vec<u32> = self.triangles(surface).iter().flat_map(|&t| mesh.triangles[t as usize]).collect();
        corners.sort_unstable();
        corners.dedup();
        corners
    }
}
