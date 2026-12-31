// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces that are to be replaced, for questions about the places near them.

use crate::ground::Ground;
use body::measure::Tree;
use body::{Body, Mesh, Shapes, Topology};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// The nearest place of a surface counts when it lies so near to the one on the facet, in millimetres; else it lies
/// beyond the border of its face.
const BESIDE: f64 = 0.01;

/// The faces of the group.
pub(super) struct Faces<'a> {
    /// Their triangles alone.
    pub mesh: Mesh,
    tree: Tree,
    /// For each triangle its surface, prepared once, and whether the front lies against the normal.
    grounds: Vec<(Ground<'a>, bool)>,
    own: Vec<usize>,
}

/// A place on the faces.
#[derive(Clone, Copy, Debug)]
pub(super) struct Near {
    pub place: Vec3,
    /// Out of the body.
    pub normal: Vec3,
}

impl<'a> Faces<'a> {
    pub fn new(shapes: &'a Shapes, body: &Body, topology: &Topology, group: &[u32]) -> Result<Faces<'a>> {
        let mut numbers: BTreeMap<u32, u32> = BTreeMap::new();
        let (mut mesh, mut own, mut grounds) = (Mesh::default(), Vec::new(), Vec::new());
        for (number, &face) in group.iter().enumerate() {
            let face = &topology.faces[face as usize];
            let surface = shapes.surfaces.get(face.surface as usize);
            let surface = surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?;
            grounds.push((Ground::new(surface), face.reversed));
            for &t in &face.triangles {
                mesh.triangles.push(body.mesh.triangles[t as usize].map(|corner| {
                    *numbers.entry(corner).or_insert_with(|| {
                        mesh.points.push(body.mesh.points[corner as usize]);
                        mesh.points.len() as u32 - 1
                    })
                }));
                mesh.surfaces.push(face.surface);
                own.push(number);
            }
        }
        Ok(Faces { tree: Tree::new(&mesh)?, mesh, grounds, own })
    }

    /// The nearest place, on the exact surface.
    pub fn near(&self, p: Vec3) -> Near {
        let facet = self.tree.nearest(p);
        let (ground, flipped) = &self.grounds[self.own[facet.triangle as usize]];
        let foot = ground.nearest(p, None);
        let exact = ground.surface.point(foot.u, foot.v);
        let is_inside = (exact - facet.point).length() <= BESIDE;
        let at = if is_inside { foot } else { ground.nearest(facet.point, None) };
        let normal = ground.surface.normal(at.u, at.v).unwrap_or(Vec3::ZERO);
        let place = if is_inside { exact } else { ground.surface.point(at.u, at.v) };
        Near { place, normal: if *flipped { -normal } else { normal } }
    }

    /// The front of a triangle.
    pub fn front(&self, triangle: usize) -> Vec3 {
        let [a, b, c] = self.mesh.triangles[triangle].map(|corner| self.mesh.points[corner as usize]);
        (b - a).cross(c - a)
    }

    pub fn area(&self) -> f64 {
        (0..self.mesh.triangles.len()).map(|t| self.front(t).length() * 0.5).sum()
    }

    /// Places all over the faces, about `step` apart, on the exact surfaces.
    pub fn places(&self, step: f64) -> Vec<Vec3> {
        let mut places = Vec::new();
        // Of triangles smaller than the step only some get a place, as many as their area asks for
        let mut waiting = 0.0;
        for (t, triangle) in self.mesh.triangles.iter().enumerate() {
            let p = triangle.map(|corner| self.mesh.points[corner as usize]);
            let long = [0, 1, 2].map(|k| (p[(k + 1) % 3] - p[k]).length());
            let k = (0..3).max_by(|a, b| long[*a].total_cmp(&long[*b])).unwrap_or(0);
            let (a, b, c) = (p[k], p[(k + 1) % 3], p[(k + 2) % 3]);
            if long[k] < step {
                waiting += self.front(t).length() * 0.5;
                if waiting < step * step {
                    continue;
                }
                waiting = 0.0;
            }
            // Rows along the longest side; a needle has few of them
            let high = (b - a).cross(c - a).length() / long[k].max(f64::MIN_POSITIVE);
            let rows = ((high / step).ceil() as usize).clamp(1, 400);
            let ground = &self.grounds[self.own[t]].0;
            for i in 0..=rows {
                let share = i as f64 / rows as f64;
                let count = ((long[k] * (1.0 - share) / step).floor() as usize).min(400);
                let count = if long[k] < step { 0 } else { count.max(1) };
                for j in 0..=count {
                    let along = if count == 0 { 0.0 } else { j as f64 / count as f64 };
                    let q = a + (c - a) * share + (b - a) * (along * (1.0 - share));
                    let foot = ground.nearest(q, None);
                    places.push(ground.surface.point(foot.u, foot.v));
                }
                if long[k] < step {
                    // Its neighbours have the other corners
                    break;
                }
            }
        }
        places
    }
}
