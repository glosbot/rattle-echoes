// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a mesh must keep to before anything can be measured on it, and how its triangles hang together.

use crate::Mesh;
use num::{Error, Result, Vec3};

/// Stands for "no triangle on the other side".
pub(crate) const NONE: u32 = u32::MAX;

pub(crate) fn corners(mesh: &Mesh, triangle: usize) -> [Vec3; 3] {
    mesh.triangles[triangle].map(|point| mesh.points[point as usize])
}

/// Whether there are triangles and all numbers in the mesh refer to something.
pub(crate) fn check(mesh: &Mesh) -> Result<()> {
    if mesh.triangles.is_empty() {
        return Err(Error::refused("the body is empty"));
    }
    if mesh.surfaces.len() != mesh.triangles.len() {
        return Err(Error::broken("the body does not have one surface number per triangle"));
    }
    if let Some(i) = mesh.points.iter().position(|p| !p.is_finite()) {
        return Err(Error::broken(format!("a coordinate of point {i} is not a finite number")));
    }
    let count = mesh.points.len();
    match mesh.triangles.iter().position(|t| t.iter().any(|&point| point as usize >= count)) {
        Some(i) => Err(Error::broken(format!("triangle {i} names a point that does not exist"))),
        None => Ok(()),
    }
}

/// Whether these triangles exist in the mesh and their corners too, as those of a face of its topology have to.
pub(crate) fn has_triangles(mesh: &Mesh, triangles: &[u32]) -> bool {
    let is_there = |t: &[u32; 3]| t.iter().all(|&point| (point as usize) < mesh.points.len());
    triangles.iter().all(|&t| mesh.triangles.get(t as usize).is_some_and(is_there))
}

/// The two points of a side. Side `3 * t + k` runs from corner k of triangle t to its next corner.
pub(crate) fn ends(mesh: &Mesh, side: u32) -> (u32, u32) {
    let triangle = mesh.triangles[(side / 3) as usize];
    let from = (side % 3) as usize;
    (triangle[from], triangle[(from + 1) % 3])
}

/// For each side the side of the neighbouring triangle on the same edge, `NONE` at the border of an open mesh.
pub(crate) fn neighbours(mesh: &Mesh) -> Result<Vec<u32>> {
    let misfit = |(from, to): (u32, u32)| {
        Error::broken(format!("the triangles at the edge from point {from} to point {to} do not fit together"))
    };
    let sides = 3 * mesh.triangles.len() as u32;
    // One drawer per point holds the sides whose smaller point it is, each with its larger point.
    let mut start = vec![0u32; mesh.points.len() + 1];
    for side in 0..sides {
        let (from, to) = ends(mesh, side);
        if from == to {
            return Err(misfit((from, to)));
        }
        start[from.min(to) as usize + 1] += 1;
    }
    for point in 1..start.len() {
        start[point] += start[point - 1];
    }
    let mut free = start.clone();
    let mut drawers = vec![(0u32, 0u32); sides as usize];
    for side in 0..sides {
        let (from, to) = ends(mesh, side);
        let place = &mut free[from.min(to) as usize];
        drawers[*place as usize] = (from.max(to), side);
        *place += 1;
    }
    let mut neighbours = vec![NONE; sides as usize];
    for point in 0..mesh.points.len() {
        let drawer = &mut drawers[start[point] as usize..start[point + 1] as usize];
        drawer.sort_unstable();
        let mut at = 0;
        while at < drawer.len() {
            let (far, one) = drawer[at];
            let same = drawer[at..].iter().take_while(|entry| entry.0 == far).count();
            if same > 1 {
                let other = drawer[at + 1].1;
                let (from, to) = ends(mesh, one);
                if same > 2 || ends(mesh, other) != (to, from) {
                    return Err(misfit((from, to)));
                }
                neighbours[one as usize] = other;
                neighbours[other as usize] = one;
            }
            at += same;
        }
    }
    Ok(neighbours)
}

/// An error at the first border of an open mesh.
pub(crate) fn closed(mesh: &Mesh, neighbours: &[u32]) -> Result<()> {
    match neighbours.iter().position(|&other| other == NONE) {
        Some(side) => {
            let (from, to) = ends(mesh, side as u32);
            Err(Error::broken(format!("the solid is open at the edge from point {from} to point {to}")))
        }
        None => Ok(()),
    }
}

/// The pieces of the mesh that hang together by edges across which `same` holds: a number for each triangle, counted
/// in the order of their first triangles, and those first triangles.
pub(crate) fn pieces(neighbours: &[u32], same: impl Fn(u32, u32) -> bool) -> (Vec<u32>, Vec<u32>) {
    let mut piece = vec![NONE; neighbours.len() / 3];
    let mut first = Vec::new();
    let mut open = Vec::new();
    for start in 0..piece.len() as u32 {
        if piece[start as usize] != NONE {
            continue;
        }
        let number = first.len() as u32;
        first.push(start);
        piece[start as usize] = number;
        open.push(start);
        while let Some(triangle) = open.pop() {
            for side in 3 * triangle..3 * triangle + 3 {
                let other = neighbours[side as usize];
                if other != NONE && piece[(other / 3) as usize] == NONE && same(triangle, other / 3) {
                    piece[(other / 3) as usize] = number;
                    open.push(other / 3);
                }
            }
        }
    }
    (piece, first)
}
