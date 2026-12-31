// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far two meshes lie from each other, in both directions.

use super::ground::{Far, Skin, farthest};
use body::Mesh;
use num::{Error, Result};

/// Pieces that one triangle may be divided into before the search is given up.
const STEPS: usize = 4_000_000;

/// The largest distances between the skins of two meshes, in millimetres. The larger one of the two is their Hausdorff
/// distance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Apart {
    /// No point of the first mesh lies farther than this from the second one.
    pub there: f64,
    /// No point of the second mesh lies farther than this from the first one.
    pub back: f64,
}

impl Apart {
    /// The larger one of the two.
    pub fn most(&self) -> f64 {
        self.there.max(self.back)
    }
}

/// How far no point of either mesh lies from the other, counting every point of all triangles and not only samples. Both
/// numbers are at most `near` millimetres too large, and never too small. Smaller numbers for `near` take longer.
///
/// Refused: an empty mesh, one with more than two triangles at a side, and a `near` that is not above 0.
pub fn apart(a: &Mesh, b: &Mesh, near: f64) -> Result<Apart> {
    if !(near > 0.0 && near.is_finite()) {
        return Err(Error::refused("the distance between two meshes needs an accuracy above 0"));
    }
    for (name, mesh) in [("first", a), ("second", b)] {
        crate::sound(mesh).map_err(|what| Error::argument(format!("the {name} mesh {what}")))?;
        if mesh.triangles.is_empty() {
            return Err(Error::refused(format!("the {name} mesh is empty, so nothing is near to it")));
        }
    }
    let (first, second) = (Skin::new(a)?, Skin::new(b)?);
    Ok(Apart { there: from_to(&first, &second, near)?, back: from_to(&second, &first, near)? })
}

/// The largest distance of the points of one skin from another, at most `near` too large.
pub fn from_to(from: &Skin, to: &Skin, near: f64) -> Result<f64> {
    let mut far = Far::default();
    for corners in &from.corners {
        far = farthest(to, *corners, far, (near, f64::INFINITY), STEPS)
            .ok_or_else(|| Error::limit("the distance of two meshes takes too long to be found so exactly"))?;
    }
    Ok(far.most)
}
