// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A tube that crosses its own axis, as in a barrel or a lemon, has an inner skin on which the parameters run the other way
//! around than its normal says. Such a face is worked out on the same circle with a negative radius around the axis,
//! where they agree, and gets the parameters of its own surface at the end.

use crate::topology::Topology;
use crate::{Body, Shapes};
use geom::Surface;
use num::Vec3;
use std::f64::consts::PI;

/// The turned surface of a face that lies on the inner skin of its tube, otherwise `None`.
pub(super) fn inner(shapes: &Shapes, body: &Body, topology: &Topology, face: usize) -> Option<Surface> {
    let own = &topology.faces[face];
    let Surface::Torus { frame, major, minor } = &shapes.surfaces[own.surface as usize] else { return None };
    if major >= minor {
        return None;
    }
    // Which skin the corners of its triangles are nearer to; at the tips both are
    let mut beside = [0.0; 2];
    for corner in own.triangles.iter().take(64).flat_map(|t| body.mesh.triangles[*t as usize]) {
        let local: Vec3 = frame.local(body.mesh.points[corner as usize]);
        let out = (local.x * local.x + local.y * local.y).sqrt();
        for (beside, middle) in beside.iter_mut().zip([*major, -major]) {
            let across = out - middle;
            *beside += ((across * across + local.z * local.z).sqrt() - minor).abs();
        }
    }
    (beside[1] < beside[0]).then(|| Surface::Torus { frame: *frame, major: -major, minor: *minor })
}

/// The parameters on the surface itself for those on the turned one.
pub(super) fn back([u, v]: [f64; 2]) -> [f64; 2] {
    [u + PI, PI - v]
}
