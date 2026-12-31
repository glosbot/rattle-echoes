// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body brought to a size: OpenSCAD's `resize()`.

use crate::deform::transformed;
use body::measure::Patch;
use body::{Body, Shapes, Topology};
use num::{Error, Matrix, Result, Vec3};

/// The body brought to a size along x, y and z, as OpenSCAD's `resize()` does it: it is stretched about the origin, so a
/// body that does not sit at the origin also moves.
///
/// `size` is the wanted length of the body's box in millimetres; 0 leaves that direction as it is. A direction with
/// size 0 and `auto` true is stretched by the same factor as the direction with the largest wanted size (the first one
/// of equally large ones). Without any wanted size nothing changes.
///
/// Refused: a negative size or one that is not finite, a size for a direction in which the body has no length, and a
/// size that makes the body flat (see [`deform::transformed`](crate::deform::transformed)).
pub fn resized(shapes: &mut Shapes, body: &Body, topology: &Topology, size: [f64; 3], auto: [bool; 3]) -> Result<Body> {
    if size.iter().any(|s| !(s.is_finite() && *s >= 0.0)) {
        return Err(Error::refused("resize: a size is 0 or more millimetres"));
    }
    let extent = extent(shapes, body, topology)?;
    let mut factors = [1.0; 3];
    for i in 0..3 {
        if size[i] > 0.0 {
            if extent[i] < 1e-9 {
                return Err(Error::refused("resize: the body has no length in a direction that is to get one"));
            }
            factors[i] = size[i] / extent[i];
        }
    }
    // The factor of the direction with the largest wanted size goes to the automatic ones
    let largest = (0..3).filter(|&i| size[i] > 0.0).fold(None, |best: Option<usize>, i| match best {
        Some(b) if size[b] >= size[i] => Some(b),
        _ => Some(i),
    });
    if let Some(largest) = largest {
        for i in 0..3 {
            if size[i] == 0.0 && auto[i] {
                factors[i] = factors[largest];
            }
        }
    }
    let [x, y, z] = factors;
    let matrix = Matrix { x: Vec3::X * x, y: Vec3::Y * y, z: Vec3::Z * z, origin: Vec3::ZERO };
    transformed(shapes, body, &matrix)
}

/// How long the body is along x, y and z, by its exact faces: the triangles of a round one end a little before it does.
fn extent(shapes: &Shapes, body: &Body, topology: &Topology) -> Result<[f64; 3]> {
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for face in 0..topology.faces.len() {
        let bounds = Patch::new(shapes, &body.mesh, topology, face)?.bounds(&Matrix::IDENTITY)?;
        let ends = [(bounds.min.x, bounds.max.x), (bounds.min.y, bounds.max.y), (bounds.min.z, bounds.max.z)];
        for (axis, (from, to)) in ends.into_iter().enumerate() {
            (low[axis], high[axis]) = (low[axis].min(from), high[axis].max(to));
        }
    }
    if low.iter().chain(&high).any(|end| !end.is_finite()) {
        return Err(Error::refused("resize: a body without faces has no size"));
    }
    Ok([0, 1, 2].map(|axis| high[axis] - low[axis]))
}
