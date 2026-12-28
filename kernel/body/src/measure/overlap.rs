// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether two solids overlap, and the volume that both share.

use super::check::{check, closed, corners, neighbours, pieces};
use super::size::area_of;
use super::{SAME, Tree};
use crate::Mesh;
use num::{Error, Result};
use std::fmt;

/// How two solids lie to each other.
#[derive(Clone, Debug, PartialEq)]
pub enum Overlap {
    /// They are more than `SAME` apart.
    Apart,
    /// They touch, but what they have in common is nowhere thicker than `SAME`.
    Touching,
    /// They share a solid.
    Common {
        /// Its volume in mm³, measured on the facets.
        volume: f64,
        /// The solid that both share.
        body: Mesh,
    },
}

impl Tree {
    /// Whether two solids overlap, and by how much. `common` computes the solid that both share, a mesh without
    /// triangles when there is none; it is asked only when the two touch. Surface bodies are refused, and an error of
    /// `common` is passed on as `broken`.
    pub fn overlap<E: fmt::Display>(
        &self,
        other: &Tree,
        common: impl FnOnce() -> std::result::Result<Mesh, E>,
    ) -> Result<Overlap> {
        if !self.closed || !other.closed {
            return Err(Error::refused("a surface body has no volume to overlap with"));
        }
        if self.bounds().square_to(&other.bounds()) > SAME * SAME || self.gap(other).distance > SAME {
            return Ok(Overlap::Apart);
        }
        let body = common()
            .map_err(|error| Error::broken(format!("what the two bodies share could not be computed: {error}")))?;
        Ok(match common_volume(&body)? {
            Some(volume) => Overlap::Common { volume, body },
            None => Overlap::Touching,
        })
    }
}

/// The volume of a solid, or `None` when each of its pieces is only a film: two faces that lie on each other can
/// leave one that is as thick as the rounding.
fn common_volume(mesh: &Mesh) -> Result<Option<f64>> {
    if mesh.triangles.is_empty() {
        return Ok(None);
    }
    check(mesh)?;
    let neighbours = neighbours(mesh)?;
    closed(mesh, &neighbours)?;
    let (piece, first) = pieces(&neighbours, |_, _| true);
    // Six times the volume and twice the area of each piece.
    let mut sizes = vec![(0.0, 0.0); first.len()];
    for (triangle, &piece) in piece.iter().enumerate() {
        let base = mesh.points[mesh.triangles[first[piece as usize] as usize][0] as usize];
        let [a, b, c] = corners(mesh, triangle).map(|p| p - base);
        let size = &mut sizes[piece as usize];
        size.0 += a.dot(b.cross(c));
        size.1 += 2.0 * area_of([a, b, c]);
    }
    // A film of thickness t has the volume t times half its area.
    let solid = sizes.iter().any(|(six, twice)| six / 6.0 > SAME * twice / 4.0);
    Ok(solid.then(|| sizes.iter().map(|size| size.0).sum::<f64>() / 6.0))
}
