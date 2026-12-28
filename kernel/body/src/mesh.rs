// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The triangles of a body.

use crate::solid::shape::Edges;
use num::Vec3;

/// Each triangle knows the exact surface it lies on, so a face is the triangles of one surface that hang together.
///
/// A solid is a closed mesh: every edge has exactly two triangles, which run along it in opposite directions. Where a
/// solid only touches itself, the points stay separate although they lie in the same place. A surface body is an open
/// mesh. Seen from outside, the corners of a triangle go counter-clockwise.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// The corners, in millimetres.
    pub points: Vec<Vec3>,
    /// Three numbers of points each.
    pub triangles: Vec<[u32; 3]>,
    /// One number per triangle, from the design's table of surfaces. All bodies of a design share that table.
    pub surfaces: Vec<u32>,
}

impl Mesh {
    /// Is this a closed solid? All numbers are finite, every edge is used once in each direction, and no two triangles
    /// have the same corners. If not, the text says what is wrong first.
    pub fn check(&self) -> Result<(), String> {
        let edges = Edges::new(self)?;
        if let Some(edge) = edges.border() {
            return Err(format!("the mesh is open between point {} and point {}", edge.ends[0], edge.ends[1]));
        }
        for (i, t) in self.triangles.iter().enumerate() {
            let others = edges.of[i].map(|edge| {
                let [a, b] = edges.edges[edge as usize].triangles;
                if a == i as u32 { b } else { a }
            });
            if others[0] == others[1] && others[1] == others[2] {
                return Err(format!("two triangles have the corners {} {} {}", t[0], t[1], t[2]));
            }
        }
        Ok(())
    }
}
