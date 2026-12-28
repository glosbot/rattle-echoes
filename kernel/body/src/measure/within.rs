// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether a point is inside a solid, judged by the exact surfaces instead of the facets.

use super::apart::Thing;
use super::approach::Side;
use super::facet::FAR;
use super::{Place, SAME, Tree};
use num::{Error, Matrix, Result, Vec3};

/// Where the way from the surface to a point is this close to being along the surface, as a cosine, it does not tell on
/// which side the point is.
const ALONG: f64 = 1e-3;

impl Tree {
    /// Whether a point is inside or outside the solid that the facets stand for, if it is so far from them that this
    /// is certain. `None` within 0.01 mm of them, where [`exact_place`] can tell, for an open surface, and for a point
    /// that is not finite.
    pub fn place_apart(&self, p: Vec3) -> Option<Place> {
        if !self.closed || !p.is_finite() || self.nearest(p).distance <= FAR {
            return None;
        }
        Some(if self.encloses(p) { Place::Inside } else { Place::Outside })
    }
}

/// Whether a point is inside, on or outside a solid, measured to its exact surfaces. `None` for a surface body, which
/// has no inside.
///
/// The tolerance is a distance in millimetres, at most 0.005. What is closer to the surface than 1e-6 mm is "on" with
/// any tolerance.
///
/// Refused for anything but a body, and an `Argument` for a point that is not finite. A `Limit` for a point beside the tip of a cone or in line with a knife's edge when
/// other parts of the body are as near.
pub fn exact_place(body: &Thing, p: Vec3, tolerance: f64) -> Result<Option<Place>> {
    let Thing::Body { tree, .. } = body else {
        return Err(Error::refused("only a body has an inside"));
    };
    if !(0.0..=0.5 * FAR).contains(&tolerance) {
        return Err(Error::argument("the tolerance of a point must be between 0 and 0.005 mm"));
    }
    if !p.is_finite() {
        return Err(Error::argument("the coordinates of a point must be finite numbers"));
    }
    if !tree.closed {
        return Ok(None);
    }
    if let Some(place) = tree.place_apart(p) {
        return Ok(Some(place));
    }
    let side = Side::new(body, Matrix::IDENTITY, Matrix::IDENTITY);
    let near = side.beside(p, FAR)?;
    if near.distance <= tolerance.max(SAME) {
        return Ok(Some(Place::On));
    }
    if let Some(place) = near.place() {
        return Ok(Some(place));
    }
    // In front of a tip there is no normal. Farther out on the way from the tip through the point, the facets decide.
    // Nothing of the surface is between the two points if it is farther from the second one than these are from each
    // other.
    let out = near.point + (p - near.point) * (3.0 * FAR / near.distance);
    let is_clear = side.beside(out, 4.0 * FAR)?.distance > (out - p).length();
    let unknown = || Error::limit("the point is too close to a tip to tell whether it is inside the body");
    tree.place_apart(out).filter(|_| is_clear).map(Some).ok_or_else(unknown)
}

/// What of an exact surface is nearest to a point.
pub(super) struct Beside {
    pub distance: f64,
    pub point: Vec3,
    /// The cosine between the way out of the body there and the way to the point. On an edge or a corner, the way out
    /// is the mean of the normals of the faces that meet, each counted by the angle that the face fills there. It says
    /// on which side the point is (Baerentzen and Aanaes, 2005); that of a single face can say the opposite beside a
    /// sharp edge. `None` where a face has no normal, as in a tip.
    pub out: Option<f64>,
}

impl Beside {
    fn place(&self) -> Option<Place> {
        let out = self.out.filter(|out| out.abs() > ALONG)?;
        Some(if out > 0.0 { Place::Outside } else { Place::Inside })
    }
}
