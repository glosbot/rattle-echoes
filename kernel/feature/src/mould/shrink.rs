// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A mould is larger than its part, because the part shrinks while it cools down.

use crate::checks::{finite, known};
use crate::moved::moved;
use body::{Body, Shapes, Topology};
use geom::Frame;
use num::{Error, Matrix, Result, Vec3};

/// The body as the mould needs it: the part shrinks by these shares of the lengths of the *mould* on the way to what `body`
/// is, along x, y and z of a frame whose origin stays. That is how ISO 294-4 counts, so every length is divided by 1 - share;
/// 0.02 makes 100 mm to 102.04 mm. Below 0 the part grows.
///
/// With three equal shares every surface keeps its kind. Otherwise planes stay planes, and a cylinder or a cone stays one if it
/// runs along an axis of the frame across which the shares are equal. All other surfaces become exact spline surfaces.
pub fn allow_shrinkage(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    frame: &Frame,
    shares: [f64; 3],
) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    if shares.iter().any(|share| !share.is_finite() || *share >= 1.0 || *share <= -1.0) || !finite(frame.origin) {
        return Err(Error::refused("a part shrinks by a share between -1 and 1"));
    }
    let factors = shares.map(|share| 1.0 / (1.0 - share));
    let put = |v: Vec3| {
        frame.x * (v.dot(frame.x) * factors[0])
            + frame.y * (v.dot(frame.y) * factors[1])
            + frame.z * (v.dot(frame.z) * factors[2])
    };
    let (x, y, z) = (put(Vec3::X), put(Vec3::Y), put(Vec3::Z));
    let mut matrix = Matrix { x, y, z, origin: frame.origin - put(frame.origin) };
    if shares[0] == shares[1] && shares[1] == shares[2] {
        // Without the last digits that the frame leaves
        let f = factors[0];
        matrix = Matrix { x: Vec3::X * f, y: Vec3::Y * f, z: Vec3::Z * f, origin: frame.origin * (1.0 - f) };
        return moved(shapes, body, &matrix);
    }
    crate::deform::image(shapes, body, topology, &matrix)
}
