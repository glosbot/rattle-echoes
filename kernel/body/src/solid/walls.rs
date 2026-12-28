// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces of several bodies that come close to each other, as far as their exact surfaces and their boxes tell.

use super::bounds::{Bounds, Tree};
use crate::Mesh;
use geom::Surface;
use num::Vec3;

/// Surfaces that come closer to each other than this many times the reach of their facets, or go so deep into each
/// other, need common corners.
const NEAR: f64 = 4.0;

/// All triangles of a body on one plane, cylinder, cone, ball or ring.
pub struct Wall<'a> {
    pub body: usize,
    mesh: &'a Mesh,
    triangles: Vec<u32>,
    pub number: u32,
    pub surface: &'a Surface,
    pub bounds: Bounds,
    /// How far the facets are from the exact surface at most.
    pub reach: f64,
}

/// A line, and the way from it to its side in the surface that it lies on.
#[derive(Clone, Copy)]
pub struct Line {
    pub start: Vec3,
    pub axis: Vec3,
    pub aside: Vec3,
}

impl Wall<'_> {
    /// The corners as they look along a line, from one side to the other: how far aside, and how far up. Only triangles
    /// between two places along the line count, and only those with a corner that is not farther up or down than `depth`.
    pub fn corners(&self, line: &Line, [low, high]: [f64; 2], depth: f64) -> Vec<(f64, f64)> {
        let up = line.aside.cross(line.axis);
        let mut found = Vec::new();
        for &i in &self.triangles {
            let corners = self.mesh.triangles[i as usize].map(|corner| self.mesh.points[corner as usize] - line.start);
            let heights = corners.map(|p| p.dot(line.axis));
            let is_between = heights.iter().any(|&height| height < high) && heights.iter().any(|&height| height > low);
            if is_between && corners.iter().any(|p| p.dot(up).abs() <= depth) {
                found.extend(corners.iter().map(|p| (p.dot(line.aside), p.dot(up))));
            }
        }
        found.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        found.dedup();
        found
    }
}

impl Wall<'_> {
    /// The sides of all its triangles, those inside of it twice.
    pub fn sides(&self) -> impl Iterator<Item = [Vec3; 2]> + '_ {
        self.triangles.iter().flat_map(|&i| {
            let t = self.mesh.triangles[i as usize].map(|corner| self.mesh.points[corner as usize]);
            [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]]
        })
    }
}

/// The walls of all bodies.
pub fn walls<'a>(surfaces: &'a [Surface], bodies: &[&'a Mesh]) -> Vec<Wall<'a>> {
    let mut walls: Vec<Wall> = Vec::new();
    // Where the wall of a surface is; that of an earlier body does not count.
    let mut place = vec![usize::MAX; surfaces.len()];
    for (body, &mesh) in bodies.iter().enumerate() {
        let first = walls.len();
        for (i, (t, &number)) in mesh.triangles.iter().zip(&mesh.surfaces).enumerate() {
            let Some(surface) = surfaces.get(number as usize) else { continue };
            let slot = &mut place[number as usize];
            if *slot == usize::MAX || *slot < first {
                if matches!(surface, Surface::Spline { .. }) {
                    continue;
                }
                *slot = walls.len();
                walls.push(Wall {
                    body,
                    mesh,
                    triangles: vec![],
                    number,
                    surface,
                    bounds: Bounds::NOTHING,
                    reach: 0.0,
                });
            }
            let wall = &mut walls[*slot];
            let corners = t.map(|corner| mesh.points.get(corner as usize).copied());
            let [Some(a), Some(b), Some(c)] = corners else { continue };
            wall.triangles.push(i as u32);
            for (from, to) in [(a, b), (b, c), (c, a)] {
                wall.bounds.add(from);
                wall.reach = wall.reach.max(off(surface, (from + to) / 2.0));
            }
        }
    }
    walls
}

/// How far a point beside a facet is from the exact surface.
fn off(surface: &Surface, p: Vec3) -> f64 {
    match surface {
        Surface::Cylinder { frame, radius } => {
            let p = frame.local(p);
            (p.x.hypot(p.y) - radius).abs()
        }
        Surface::Cone { frame, radius, half_angle } => {
            let p = frame.local(p);
            (p.x.hypot(p.y) - (radius + p.z * half_angle.tan()).abs()).abs()
        }
        Surface::Sphere { frame, radius } => ((p - frame.origin).length() - radius).abs(),
        Surface::Torus { .. } => surface.nearest(p).distance.abs(),
        _ => 0.0,
    }
}

/// How close two walls have to be to be looked at.
pub fn margin(a: &Wall, b: &Wall, tolerance: f64) -> f64 {
    4.0 * tolerance + NEAR * (a.reach + b.reach)
}

/// The pairs of walls of different bodies whose boxes are close together, each once; the first one is not flat.
pub fn neighbours(walls: &[Wall], tolerance: f64) -> Vec<[usize; 2]> {
    let is_flat = |wall: &Wall| matches!(wall.surface, Surface::Plane { .. });
    if walls.iter().all(is_flat) {
        return Vec::new();
    }
    let grown = |wall: &Wall| wall.bounds.grown(4.0 * tolerance + NEAR * wall.reach);
    let tree = Tree::new(walls.iter().enumerate().map(|(i, wall)| (i as u32, grown(wall))).collect());
    let (mut pairs, mut found) = (Vec::new(), Vec::new());
    for (i, wall) in walls.iter().enumerate().filter(|(_, wall)| !is_flat(wall)) {
        found.clear();
        tree.find(&grown(wall), &mut found);
        found.sort_unstable();
        let others = found.iter().map(|&other| other as usize);
        let others = others.filter(|&j| walls[j].body != wall.body && (j > i || is_flat(&walls[j])));
        pairs.extend(others.map(|j| [i, j]));
    }
    pairs
}
