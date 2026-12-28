// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that a join and a cut have made together, such as a boss with a hole that goes on into the plate.
//!
//! The flat faces around the chosen ones divide the room. What the body has beyond one of them was joined, and what is
//! empty behind all of them was cut away. Every piece found that way has to be enclosed by chosen faces and by the
//! planes around them, and every chosen face has to belong to one.

use super::faces::Feature;
use super::features::Operation;
use crate::cuboid;
use crate::outline::SAME;
use body::measure::{Tree, bounds};
use body::{Body, Mesh, Shapes, Topology, cut, intersect, pieces};
use geom::{Frame, Surface};
use num::{Result, Vec3};
use std::collections::BTreeSet;

/// What was joined, then what was cut away. `None` when the faces around are not flat, or when the pieces and the
/// chosen faces do not fit.
pub(super) fn mixed(
    shapes: &mut Shapes,
    body: &Body,
    parts: &Topology,
    group: &BTreeSet<u32>,
) -> Result<Option<Vec<Feature>>> {
    let mut planes: Vec<(u32, Frame)> = Vec::new();
    for edge in &parts.edges {
        let (inside, outside): (Vec<u32>, Vec<u32>) = edge.faces.iter().partition(|face| group.contains(face));
        for face in outside.iter().filter(|_| !inside.is_empty()).map(|face| &parts.faces[*face as usize]) {
            let Surface::Plane { frame } = &shapes.surfaces[face.surface as usize] else { return Ok(None) };
            // Its z leads out of the body.
            let frame = if face.reversed { Frame { y: -frame.y, z: -frame.z, ..*frame } } else { *frame };
            if !planes.iter().any(|(number, known)| *number == face.surface && known.z == frame.z) {
                planes.push((face.surface, frame));
            }
        }
    }
    let triangles = || group.iter().flat_map(|face| &parts.faces[*face as usize].triangles).map(|t| *t as usize);
    let own = Mesh {
        points: body.mesh.points.clone(),
        triangles: triangles().map(|t| body.mesh.triangles[t]).collect(),
        surfaces: triangles().map(|t| body.mesh.surfaces[t]).collect(),
    };
    let chosen = Skin { tree: Tree::new(&own)?, middles: middles(&own) };
    let room = bounds(&own, &Frame::WORLD)?;
    let (middle, size) = (room.middle(), (room.max - room.min).length());

    let numbers: Vec<u32> = planes.iter().map(|(number, _)| *number).collect();
    let mut found = Vec::new();
    let mut covered = vec![false; chosen.middles.len()];
    for (_, plane) in &planes {
        let beyond = beside(shapes, plane, middle, 2.0 * size, 1.0)?;
        let there = intersect(shapes, body, &beyond)?;
        if !chosen.takes(&there, &numbers, Operation::Join, &mut covered, &mut found)? {
            return Ok(None);
        }
    }
    let mut empty = cuboid(shapes, &Frame { origin: middle, ..Frame::WORLD }, Vec3::new(1.0, 1.0, 1.0) * (2.0 * size))?;
    for (_, plane) in &planes {
        let behind = beside(shapes, plane, middle, 2.0 * size, -1.0)?;
        empty = intersect(shapes, &empty, &behind)?;
        if empty.mesh.triangles.is_empty() {
            return Ok(None);
        }
    }
    let empty = cut(shapes, &empty, &[body])?;
    let fits = chosen.takes(&empty, &numbers, Operation::Cut, &mut covered, &mut found)?;
    Ok((fits && covered.iter().all(|covered| *covered)).then_some(found))
}

/// A block on one side of a plane that covers everything within `reach` around a point there.
fn beside(shapes: &mut Shapes, plane: &Frame, middle: Vec3, reach: f64, side: f64) -> Result<Body> {
    let foot = middle - plane.z * (middle - plane.origin).dot(plane.z);
    let origin = foot + plane.z * (side * reach);
    cuboid(shapes, &Frame { origin, ..*plane }, Vec3::new(1.0, 1.0, 1.0) * (2.0 * reach))
}

/// The chosen faces.
struct Skin {
    tree: Tree,
    /// The middle of each triangle.
    middles: Vec<Vec3>,
}

impl Skin {
    /// Picks the pieces of a body that have chosen faces. False when one of them has others, too, that are not on these
    /// surfaces.
    fn takes(
        &self,
        all: &Body,
        planes: &[u32],
        operation: Operation,
        covered: &mut [bool],
        found: &mut Vec<Feature>,
    ) -> Result<bool> {
        for piece in pieces(all)? {
            let tree = Tree::new(&piece.mesh)?;
            let mut meets = false;
            for (middle, covered) in self.middles.iter().zip(covered.iter_mut()) {
                if tree.nearest(*middle).distance <= SAME {
                    (meets, *covered) = (true, true);
                }
            }
            if !meets {
                continue;
            }
            let own = |(middle, surface): (&Vec3, &u32)| {
                planes.contains(surface) || self.tree.nearest(*middle).distance <= SAME
            };
            if !middles(&piece.mesh).iter().zip(&piece.mesh.surfaces).all(own) {
                return Ok(false);
            }
            found.push(Feature { tool: piece, operation });
        }
        Ok(true)
    }
}

fn middles(mesh: &Mesh) -> Vec<Vec3> {
    let middle = |t: &[u32; 3]| t.iter().fold(Vec3::ZERO, |sum, i| sum + mesh.points[*i as usize]) / 3.0;
    mesh.triangles.iter().map(middle).collect()
}
