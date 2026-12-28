// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The exact box around whole bodies, and a frame of thin bars that shows it.

use crate::draw::block;
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut,
    measures::{Bounds, Patch},
    moved, topology,
};

/// The smallest box around the bodies with sides along the axes of the frame, in coordinates of the frame. It comes from
/// the exact edges and surfaces of every face.
pub(super) fn around(shapes: &Shapes, bodies: &[&Body], frame: &Frame) -> Result<Bounds> {
    // Where a point of space lies, counted along the axes of the frame.
    let along = |x: Vec3| Vec3::new(x.dot(frame.x), x.dot(frame.y), x.dot(frame.z));
    let place = Matrix { x: along(Vec3::X), y: along(Vec3::Y), z: along(Vec3::Z), origin: -along(frame.origin) };
    let mut all: Option<Bounds> = None;
    for body in bodies {
        let topology = topology(shapes, body)?;
        for face in 0..topology.faces.len() {
            let one = Patch::new(shapes, &body.mesh, &topology, face)?.bounds(&place)?;
            all = Some(all.map_or(one, |all| Bounds {
                min: Vec3::new(all.min.x.min(one.min.x), all.min.y.min(one.min.y), all.min.z.min(one.min.z)),
                max: Vec3::new(all.max.x.max(one.max.x), all.max.y.max(one.max.y), all.max.z.max(one.max.z)),
            }));
        }
    }
    all.ok_or_else(|| Error::argument("no face to put a box around"))
}

/// The twelve edges of a box as square bars just outside it, so that they cross nothing that lies inside.
pub(super) fn cage(shapes: &mut Shapes, found: Bounds, frame: &Frame, bar: f64) -> Result<Body> {
    let (low, high, out) = (found.min, found.max, Vec3::new(bar, bar, bar));
    let whole = block(shapes, low - out, high + out)?;
    let far = out * 2.0;
    let holes = [
        block(shapes, Vec3::new(low.x - far.x, low.y, low.z), Vec3::new(high.x + far.x, high.y, high.z))?,
        block(shapes, Vec3::new(low.x, low.y - far.y, low.z), Vec3::new(high.x, high.y + far.y, high.z))?,
        block(shapes, Vec3::new(low.x, low.y, low.z - far.z), Vec3::new(high.x, high.y, high.z + far.z))?,
    ];
    let bars = cut(shapes, &whole, &holes.iter().collect::<Vec<_>>())?;
    let stood = Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
    moved(shapes, &bars, &stood)
}
