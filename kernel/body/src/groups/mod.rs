// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of a mesh: what hangs together, groups of triangles like the faces of a part, and meshes with some of them
//! only.
//!
//! A group is a list of numbers of triangles in rising order, and a list of groups is in the order of their lowest
//! triangles. So the same mesh gives the same groups on every computer. All of it also takes open meshes and meshes from
//! files, where more than two triangles can meet at an edge; only points in one place need to have one number, which
//! `mesh::repair` sees to.

mod around;
mod beside;
mod change;
mod straight;

pub use around::{borders, grow, grow_flat};
pub use beside::Neighbours;
pub use change::{areas, combined, large_only, numbered, only, without};
pub use straight::keep_straight;

use crate::solid::meet::Groups;
use crate::{Mesh, solid};
use beside::normals;
use num::{Error, Result, Vec3};
use std::f64::consts::PI;

/// What hangs together by edges. Two bodies in one mesh are two pieces, a cavity is a piece beside the skin around it, and
/// parts of a closed mesh that only touch in a point or along an edge are pieces of their own.
///
/// `body::pieces` gives the bodies of a solid instead, where a cavity stays with the body around it.
pub fn pieces(mesh: &Mesh) -> Result<Vec<Vec<u32>>> {
    joined(mesh, &Neighbours::new(mesh)?, |_, _| true)
}

/// Groups of triangles like the faces of a part: neighbours hang together where their normals differ by less than an
/// angle, in radians, above 0 and at most π. A bend made of many small steps stays one group, however far it turns.
///
/// An angle less than 1e-9 below the limit counts as equal to it, so it divides. A triangle without an area has no
/// normal; it goes with the neighbour at its longest side.
pub fn by_angle(mesh: &Mesh, angle: f64) -> Result<Vec<Vec<u32>>> {
    let limit = Limit::new(angle)?;
    let beside = Neighbours::new(mesh)?;
    let normals = normals(mesh, &beside);
    joined(mesh, &beside, |a, b| limit.holds(normals[a as usize], normals[b as usize]))
}

/// The faces of a body: the triangles of one surface that hang together.
pub fn by_surface(mesh: &Mesh) -> Result<Vec<Vec<u32>>> {
    joined(mesh, &Neighbours::new(mesh)?, |a, b| mesh.surfaces[a as usize] == mesh.surfaces[b as usize])
}

/// The groups that neighbours make for which `hold` is true.
fn joined(mesh: &Mesh, beside: &Neighbours, hold: impl Fn(u32, u32) -> bool) -> Result<Vec<Vec<u32>>> {
    let count = mesh.triangles.len();
    let mut group = Groups::new(count);
    for a in 0..count as u32 {
        for (_, b) in beside.of(a) {
            if a < b && hold(a, b) {
                group.join(a, b);
            }
        }
    }
    // The first of a group has the lowest number, so the groups come in the right order
    let mut place = vec![u32::MAX; count];
    let mut groups: Vec<Vec<u32>> = Vec::new();
    for t in 0..count as u32 {
        let first = group.of(t) as usize;
        if place[first] == u32::MAX {
            place[first] = groups.len() as u32;
            groups.push(Vec::new());
        }
        groups[place[first] as usize].push(t);
    }
    Ok(groups)
}

/// How far below the limit an angle, in radians, still counts as equal to it. Normals are right to some 1e-15, and a
/// prism whose corners were rounded that way must not fall apart at the angle that somebody computed for it.
const EQUAL: f64 = 1e-9;

/// The largest angle between two normals that hang together, as a direction. Compared without a sine for each pair, so
/// that every computer decides alike.
struct Limit {
    sin: f64,
    cos: f64,
}

impl Limit {
    fn new(angle: f64) -> Result<Limit> {
        if !(angle > EQUAL && angle <= PI) {
            return Err(Error::refused(format!("groups: an angle of {angle}; it goes from {EQUAL} to {PI}")));
        }
        let (sin, cos) = (angle - EQUAL).sin_cos();
        Ok(Limit { sin, cos })
    }

    /// Whether the angle between two directions of any length is smaller.
    fn holds(&self, a: Vec3, b: Vec3) -> bool {
        // The sine of what is left up to the limit; it is above 0 because both angles lie between 0 and π
        self.sin * a.dot(b) - self.cos * a.cross(b).length() > 0.0
    }
}

/// What every function here asks of a mesh first.
fn sound(mesh: &Mesh) -> Result<()> {
    solid::sound(mesh).map_err(|what| Error::argument(format!("groups: the mesh {what}")))
}

/// The chosen triangles in rising order, each once.
fn chosen(mesh: &Mesh, triangles: &[u32]) -> Result<Vec<u32>> {
    let mut all = triangles.to_vec();
    all.sort_unstable();
    all.dedup();
    let count = mesh.triangles.len();
    match all.last() {
        Some(&last) if last as usize >= count => {
            Err(Error::argument(format!("groups: triangle {last} of a mesh that has {count}")))
        }
        _ => Ok(all),
    }
}
