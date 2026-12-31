// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces of an old body that a new one takes over with their triangles.

use super::edges::Edges;
use super::net::{Facets, OWN};
use crate::Mesh;
use crate::exact::{self, Side};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// What a new body takes over from an old one. Most steps change few faces of a body, and cutting a long face on a spline
/// surface into triangles takes seconds.
#[derive(Clone, Copy, Debug)]
pub struct Kept<'a> {
    /// The triangles of the old body.
    pub mesh: &'a Mesh,
    /// For every edge of the new body, the points along it in that mesh, from its start to its end; a closed edge ends
    /// with the first one again. What stands here for an edge without a face that is kept does not matter.
    pub lines: &'a [Vec<u32>],
    /// For every face of the new body, its triangles in that mesh if surface and borders are still the same.
    pub faces: &'a [Option<&'a [u32]>],
}

impl Kept<'_> {
    /// Nothing of this mesh is kept.
    pub(crate) fn nothing(mesh: &Mesh) -> Kept<'_> {
        Kept { mesh, lines: &[], faces: &[] }
    }

    pub(super) fn check(&self, exact: &exact::Body, loops: &[Vec<Vec<Side>>]) -> Result<()> {
        let points = self.mesh.points.len() as u32;
        for (face, triangles) in self.faces.iter().enumerate() {
            let Some(triangles) = triangles else { continue };
            let sides = loops.get(face).ok_or_else(|| Error::argument("a face is kept that does not exist"))?;
            let whole = |side: &Side| {
                let edge = &exact.edges[side.edge as usize];
                self.lines.get(side.edge as usize).is_some_and(|line| {
                    line.len() > 1
                        && line.iter().all(|point| *point < points)
                        && (edge.start == edge.end) == (line.first() == line.last())
                })
            };
            if !sides.iter().flatten().all(whole) {
                return Err(Error::argument(format!("face {face} is kept without the points along its edges")));
            }
            if triangles.iter().any(|t| self.mesh.triangles.len() <= *t as usize) {
                return Err(Error::argument(format!("face {face} is kept with triangles that do not exist")));
            }
        }
        Ok(())
    }

    /// The places along the edges of the faces that are kept.
    pub(super) fn places(&self, count: usize, loops: &[Vec<Vec<Side>>]) -> Vec<Option<Vec<Vec3>>> {
        let mut result = vec![None; count];
        for (_, loops) in self.faces.iter().zip(loops).filter(|(kept, _)| kept.is_some()) {
            for side in loops.iter().flatten() {
                let line = &self.lines[side.edge as usize];
                result[side.edge as usize]
                    .get_or_insert_with(|| line.iter().map(|point| self.mesh.points[*point as usize]).collect());
            }
        }
        result
    }

    /// The triangles of a face, if it is kept.
    pub(super) fn facets(&self, face: usize, loops: &[Vec<Side>], edges: &Edges) -> Option<Facets> {
        let triangles = (*self.faces.get(face)?)?;
        let mut numbers: BTreeMap<u32, u32> = BTreeMap::new();
        for side in loops.iter().flatten() {
            let edge = side.edge as usize;
            numbers.extend(self.lines[edge].iter().copied().zip(edges.of[edge].iter().copied()));
        }
        let mut facets = Facets::default();
        for t in triangles {
            facets.triangles.push(self.mesh.triangles[*t as usize].map(|point| {
                *numbers.entry(point).or_insert_with(|| {
                    facets.own.push(self.mesh.points[point as usize]);
                    OWN + (facets.own.len() as u32 - 1)
                })
            }));
        }
        Some(facets)
    }
}
