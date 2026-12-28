// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One point on a face.

use super::check::corners;
use super::facet::FAR;
use super::patch::{Patch, Side};
use super::size::area_of;
use super::{SAME, Tree};
use crate::{Mesh, Shapes, Topology};
use num::{Error, Result, Vec3};

/// Into so many parts the box around a face is divided, one after the other, until a crossing lies on the face.
const PARTS: [u32; 5] = [2, 5, 11, 23, 47];

/// A point on a face, for questions that any of its places can answer: how high a flat face lies, or which way it
/// looks. `mesh` is that of the body whose `topology` is given, and `face` is a number in `Topology::faces`.
///
/// The box around the face in u and v of its surface ([`Patch::range`]) is divided into 2, 5, 11, 23 and 47 parts both
/// ways. The answer is the first crossing that lies inside the face, not on its border: the middle of the box, unless a
/// hole or a notch is there. On a face too thin for all of them it is the middle of its largest triangle, put onto the
/// surface. The point lies on the exact surface and inside of the exact edges, up to 1e-6 mm.
///
/// A `Limit` when not even the largest triangle has its middle on the face.
pub fn point_on_face(shapes: &Shapes, mesh: &Mesh, topology: &Topology, face: usize) -> Result<Vec3> {
    let patch = Patch::new(shapes, mesh, topology, face)?;
    let [(u, last_u), (v, last_v)] = patch.range()?;
    let at = |u: f64, v: f64| (patch.side(u, v) == Side::Inside).then(|| patch.point(u, v)).flatten();
    if let Some(point) = at(0.5 * (u + last_u), 0.5 * (v + last_v)) {
        return Ok(point);
    }
    // From here on most crossings lie beside the face, which a tree tells quickly.
    let triangles: Vec<[Vec3; 3]> = patch.face.triangles.iter().map(|&t| corners(mesh, t as usize)).collect();
    let tree = Tree::build(&triangles, false, Vec::new());
    let is_near = |point: Vec3| tree.nearest(point).distance <= FAR + SAME;
    for parts in PARTS {
        let part = |of: u32| f64::from(of) / f64::from(parts);
        for i in 1..parts {
            for j in 1..parts {
                let (u, v) = (u + (last_u - u) * part(i), v + (last_v - v) * part(j));
                if patch.point(u, v).is_some_and(is_near)
                    && let Some(point) = at(u, v)
                {
                    return Ok(point);
                }
            }
        }
    }
    let mut largest = (-1.0, Vec3::ZERO);
    for [a, b, c] in triangles {
        let area = area_of([a, b, c]);
        if area > largest.0 {
            largest = (area, (a + b + c) / 3.0);
        }
    }
    let foot = patch.ground().nearest(largest.1);
    at(foot.u, foot.v).ok_or_else(|| Error::limit("no point was found on a very thin face"))
}
