// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How good the triangles of a mesh are.

use body::Mesh;
use num::{Error, Result};

/// The sides and angles of the triangles of a mesh. Lengths in millimetres, angles in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// The shortest and the longest side.
    pub sides: [f64; 2],
    /// The mean length of the sides.
    pub mean: f64,
    /// The smallest angle of any triangle.
    pub least: f64,
    /// The mean of the smallest angles of all triangles: a third of `PI` when all sides are equal.
    pub usual: f64,
}

/// Measures all triangles. Refused: a mesh without any.
pub fn quality(mesh: &Mesh) -> Result<Quality> {
    crate::sound(mesh).map_err(|what| Error::argument(format!("the mesh {what}")))?;
    if mesh.triangles.is_empty() {
        return Err(Error::refused("an empty mesh has no triangles to measure"));
    }
    let count = mesh.triangles.len() as f64;
    let mut made = Quality { sides: [f64::INFINITY, 0.0], mean: 0.0, least: f64::INFINITY, usual: 0.0 };
    for t in &mesh.triangles {
        let corners = t.map(|corner| mesh.points[corner as usize]);
        let mut least = f64::INFINITY;
        for k in 0..3 {
            let (to, back) = (corners[(k + 1) % 3] - corners[k], corners[(k + 2) % 3] - corners[k]);
            let side = to.length();
            made.sides = [made.sides[0].min(side), made.sides[1].max(side)];
            made.mean += side / (3.0 * count);
            least = least.min(to.cross(back).length().atan2(to.dot(back)));
        }
        made.least = made.least.min(least);
        made.usual += least / count;
    }
    Ok(made)
}
