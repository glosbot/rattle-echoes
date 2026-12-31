// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The room on one side of a plane, as a body to cut with.

use super::{check, polygon};
use crate::{Extrude, extrude};
use body::{Body, Shapes};
use geom::Frame;
use num::{Error, Result, Vec3};

/// How far the block goes beyond the bodies, as a part of their size, and at least in millimetres.
const BEYOND: (f64, f64) = (0.1, 1.0);

/// Everything below a plane, as far as the given bodies reach and a bit further, so that cutting with it is exact. The
/// plane is x and y of the frame, and z points out of the material. To keep what lies below, take the common part with
/// it; to keep what lies above, cut it off.
///
/// It is a block that goes a tenth of the size of the bodies beyond them, and at least 1 mm. Only its upper face touches
/// or crosses them. When they all lie above the plane, the block below it is there too and does not reach them, so
/// cutting with it changes nothing. A room with a bent border is made by `body::split`, which divides by a surface body.
///
/// Refused: no body, and bodies without triangles.
pub fn half_space(shapes: &mut Shapes, plane: &Frame, around: &[&Body]) -> Result<Body> {
    check("a half space", plane, &[])?;
    let points = around.iter().flat_map(|body| &body.mesh.points).map(|p| plane.local(*p));
    let (mut low, mut high) = (Vec3::new(f64::INFINITY, f64::INFINITY, 0.0), Vec3::ZERO);
    (high.x, high.y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in points {
        low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    }
    if low.x > high.x {
        return Err(Error::refused("a half space around no body; it has to know how far it must reach"));
    }
    check("a half space", plane, &[low.x, low.y, low.z, high.x, high.y, high.z])?;
    let more = (BEYOND.0 * (high - low).length()).max(BEYOND.1);
    let (a, b, c, d) = (low.x - more, low.y - more, high.x + more, high.y + more);
    let borders = [polygon(&[(a, b), (c, b), (c, d), (a, d)])];
    let step =
        Extrude { place: *plane, borders: &borders, start: low.z - more, end: 0.0, taper: [0.0; 2], solid: true };
    extrude(shapes, &step)
}
