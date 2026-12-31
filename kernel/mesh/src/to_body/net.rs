// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What lies beside what in a mesh.

use body::Mesh;
use num::{Error, Result, Vec3};
use std::collections::HashMap;

/// A mesh whose triangles know their neighbours.
pub struct Net {
    /// The mesh itself.
    pub mesh: Mesh,
    /// For each side of each triangle, from corner k to the next, the triangle beyond it and the number of the side there.
    pub beyond: Vec<[Option<(u32, u8)>; 3]>,
    /// The normal of each triangle, with twice its area as the length.
    pub normals: Vec<Vec3>,
    /// The largest side of the box around it.
    pub size: f64,
}

impl Net {
    /// Refused: a side with two triangles that run the same way along it, or with more than two; `repair` is there for
    /// such a mesh. An `Argument`: a mesh whose numbers lead nowhere.
    pub fn new(mesh: &Mesh, near: f64) -> Result<Net> {
        crate::sound(mesh).map_err(|what| Error::argument(format!("the mesh {what}")))?;
        if mesh.triangles.is_empty() {
            return Err(Error::refused("a mesh without triangles has no faces"));
        }
        let mut sides: HashMap<(u32, u32), (u32, u8)> = HashMap::with_capacity(3 * mesh.triangles.len());
        for (i, t) in mesh.triangles.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if a == b || sides.insert((a, b), (i as u32, k as u8)).is_some() {
                    return Err(Error::refused(format!(
                        "the triangles of the mesh do not fit together at triangle {i}: repair it first"
                    )));
                }
            }
        }
        let beyond = |t: &[u32; 3]| [0, 1, 2].map(|k| sides.get(&(t[(k + 1) % 3], t[k])).copied());
        let beyond = mesh.triangles.iter().map(beyond).collect();
        let mesh = Mesh { points: whole(&mesh.points, near), ..mesh.clone() };
        let normals = mesh.triangles.iter().map(|t| {
            let [a, b, c] = t.map(|p| mesh.points[p as usize]);
            (b - a).cross(c - a)
        });
        let normals = normals.collect();
        let used = || mesh.triangles.iter().flatten().map(|p| mesh.points[*p as usize]);
        let side = |of: fn(Vec3) -> f64| {
            used().map(of).fold(f64::NEG_INFINITY, f64::max) - used().map(of).fold(f64::INFINITY, f64::min)
        };
        let size = side(|p| p.x).max(side(|p| p.y)).max(side(|p| p.z));
        Ok(Net { beyond, normals, size, mesh })
    }

    /// Whether every side has a triangle on both sides.
    pub fn is_closed(&self) -> bool {
        self.beyond.iter().flatten().all(Option::is_some)
    }

    /// The corners of a triangle.
    pub fn corners(&self, t: u32) -> [Vec3; 3] {
        self.mesh.triangles[t as usize].map(|p| self.mesh.points[p as usize])
    }
}

/// Files with binary triangles hold numbers of 24 bits: 10.1 comes back as 10.1000003815. When all numbers of a mesh are of
/// that kind, each becomes the shortest decimal one that is stored in the same way, but none moves by more than `near`:
/// far away these numbers are too coarse to say what was meant.
fn whole(points: &[Vec3], near: f64) -> Vec<Vec3> {
    let is_short = |x: f64| f64::from(x as f32) == x;
    if !points.iter().all(|p| is_short(p.x) && is_short(p.y) && is_short(p.z)) {
        return points.to_vec();
    }
    let one = |x: f64| {
        let decimal = (x as f32).to_string().parse().unwrap_or(x);
        if (decimal - x).abs() <= near { decimal } else { x }
    };
    points.iter().map(|p| Vec3::new(one(p.x), one(p.y), one(p.z))).collect()
}
