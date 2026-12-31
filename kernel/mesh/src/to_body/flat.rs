// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body with one flat face for all triangles that lie in one plane.

use super::net::Net;
use super::planes::{Flat, patches};
use super::small::onto;
use body::{Body, Mesh, Shapes, groups::keep_straight};
use geom::DISTANCE;
use num::{Error, Result, Vec3};

/// The body between the triangles of a mesh. Neighbours whose corners lie within `near` millimetres of one plane become one
/// flat face, and the corners move to where the planes around them meet. The body is a solid when the mesh is closed and a
/// surface body otherwise. The surface numbers of the mesh do not count.
///
/// Numbers that a file has stored with 24 bits become the decimal ones that were meant, such as 10.1.
///
/// Refused: a mesh whose triangles do not fit together, which `repair` can change, and one whose corners lie farther beside
/// their planes than a body allows.
pub fn flat(shapes: &mut Shapes, mesh: &Mesh, near: f64) -> Result<Body> {
    if !(near >= 0.0 && near.is_finite()) {
        return Err(Error::refused("the distance for points in one plane has to be 0 or more"));
    }
    let net = Net::new(mesh, near)?;
    let (patches, of) = patches(&net, near);
    let mut numbers: Vec<(Flat, u32)> = Vec::new();
    let mut known: std::collections::HashMap<[u64; 4], u32> = std::collections::HashMap::new();
    for patch in &patches {
        let Flat { normal, height } = patch.flat;
        let key = [normal.x, normal.y, normal.z, height].map(f64::to_bits);
        let surface = || patch.flat.surface().ok_or_else(|| Error::broken("a flat face without a direction"));
        let number = match known.get(&key) {
            Some(number) => *number,
            None => {
                // Looking for equal ones among all surfaces would take too long for many faces
                shapes.surfaces.push(surface()?);
                shapes.surfaces.len() as u32 - 1
            }
        };
        known.insert(key, number);
        numbers.push((patch.flat, number));
    }
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); net.mesh.points.len()];
    for (t, &patch) in net.mesh.triangles.iter().zip(&of) {
        for &p in t {
            if !around[p as usize].contains(&patch) {
                around[p as usize].push(patch);
            }
        }
    }
    let mut points = net.mesh.points.clone();
    let mut farthest: f64 = 0.0;
    for (p, around) in points.iter_mut().zip(&around) {
        let above = |p: Vec3| -> Vec<(Vec3, f64)> {
            around.iter().map(|&i| numbers[i as usize].0).map(|flat| (flat.normal, flat.above(p))).collect()
        };
        *p = *p + onto(&above(*p), 10.0 * near);
        farthest = above(*p).iter().fold(farthest, |far, plane| far.max(plane.1.abs()));
    }
    if farthest > DISTANCE {
        return Err(Error::refused(format!(
            "a corner lies {farthest:.4} mm beside the plane of a face; take a smaller distance for points in one plane"
        )));
    }
    let surfaces = of.iter().map(|&patch| numbers[patch as usize].1).collect();
    let solid = net.is_closed();
    let body = Body { mesh: Mesh { points, triangles: net.mesh.triangles, surfaces }, solid };
    if !solid {
        keep_straight(shapes, &body)?;
    }
    Ok(body)
}
