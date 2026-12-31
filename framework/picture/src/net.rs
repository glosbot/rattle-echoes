// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies made of a great many small flat triangles, such as lattices and scans.
//!
//! Each of their triangles is a face of its own. With a line around every one of them the picture turns black and shows
//! nothing of the shape, so the lines between them are left out where the skin hardly bends. Where it bends more, a line
//! is a corner of the shape only when it goes on: a coarse net bends here and there without having a corner.
//!
//! With one direction for each triangle a shining net looks like cut glass. So each of their corners gets the direction in
//! which the skin around it faces.

use body::{Mesh, Shapes};
use geom::Surface;
use num::Vec3;

/// With fewer such faces the lines between them are drawn: the body is one that has corners.
const MANY: usize = 3000;
/// A triangle that a cut went through is a face of a few triangles.
const PARTS: u32 = 4;
/// The cosine of the largest angle between two faces without a line between them: 40 degrees.
const BEND: f64 = 0.766;
/// So many lines that hang together are a corner of the shape.
const LONG: usize = 6;

/// The small flat faces of a body that has a great many of them.
pub struct Net<'a> {
    shapes: &'a Shapes,
    mesh: &'a Mesh,
    /// For each surface of the table, whether it is one of them.
    small: Vec<bool>,
    /// The two faces of each line that the skin bends at, but that ends too soon to be a corner. Sorted.
    short: Vec<[u32; 2]>,
}

impl<'a> Net<'a> {
    /// `None` for a body that is no such net.
    pub fn new(shapes: &'a Shapes, mesh: &'a Mesh) -> Option<Net<'a>> {
        if mesh.triangles.len() < MANY {
            return None;
        }
        let mut parts = vec![0u32; shapes.surfaces.len()];
        for &surface in &mesh.surfaces {
            parts[surface as usize] += 1;
        }
        let is_small = |(surface, &parts): (&Surface, &u32)| {
            (1..=PARTS).contains(&parts) && matches!(surface, Surface::Plane { .. })
        };
        let small: Vec<bool> = shapes.surfaces.iter().zip(&parts).map(is_small).collect();
        if small.iter().filter(|small| **small).count() < MANY {
            return None;
        }
        let mut net = Net { shapes, mesh, small, short: Vec::new() };
        net.short = net.short_lines();
        Some(net)
    }

    /// See `short`.
    fn short_lines(&self) -> Vec<[u32; 2]> {
        let bends: Vec<_> = sides(self.mesh)
            .chunk_by(|one, next| one.0 == next.0)
            .filter_map(|same| match same {
                [(ends, one), (_, other)] => Some((*ends, [*one, *other])),
                _ => None,
            })
            .filter(|(_, pair)| self.bend(*pair).is_some_and(|bend| bend <= BEND))
            .collect();
        // Every point leads to another one of its lines, in the end to the same point for all lines that hang together.
        let mut leads: Vec<u32> = (0..self.mesh.points.len() as u32).collect();
        for ([from, to], _) in &bends {
            let (from, to) = (last(&mut leads, *from), last(&mut leads, *to));
            leads[from as usize] = to;
        }
        let mut lines = vec![0; leads.len()];
        for ([from, _], _) in &bends {
            lines[last(&mut leads, *from) as usize] += 1;
        }
        let mut is_short = |ends: &[u32; 2]| lines[last(&mut leads, ends[0]) as usize] < LONG;
        let mut short: Vec<_> =
            bends.iter().filter(|(ends, _)| is_short(ends)).map(|(_, pair)| self.faces(*pair)).collect();
        short.sort_unstable();
        short
    }

    /// The numbers of the surfaces of two triangles, the smaller one first.
    fn faces(&self, triangles: [u32; 2]) -> [u32; 2] {
        let [one, other] = triangles.map(|triangle| self.mesh.surfaces[triangle as usize]);
        [one.min(other), one.max(other)]
    }

    /// The cosine of the angle between two small flat faces.
    fn bend(&self, triangles: [u32; 2]) -> Option<f64> {
        let [one, other] = triangles.map(|triangle| self.outwards(triangle));
        one.zip(other).map(|(one, other)| one.dot(other))
    }

    /// Whether the line between two triangles of the body is left out: both are small flat faces, and the skin bends
    /// little from one to the other, or only for a short way.
    pub fn hides(&self, triangles: [u32; 2]) -> bool {
        let is_short = || self.short.binary_search(&self.faces(triangles)).is_ok();
        self.bend(triangles).is_some_and(|bend| bend > BEND || is_short())
    }

    /// For each triangle the directions, out of the body, in which its corners face: the mean of the small flat faces
    /// around the point that one gets to without a bend of more than 40 degrees, each counted by its angle there. `None`
    /// for a triangle that is none of them.
    pub fn corners(&self) -> Vec<Option<[Vec3; 3]>> {
        let triangles = &self.mesh.triangles;
        // Every corner leads to another one, in the end to the same for all that face the same way.
        let mut leads: Vec<u32> = (0..triangles.len() as u32 * 3).collect();
        for same in sides(self.mesh).chunk_by(|one, next| one.0 == next.0) {
            let [(ends, one), (_, other)] = *same else { continue };
            if self.bend([one, other]).is_none_or(|bend| bend <= BEND) {
                continue;
            }
            for end in ends {
                let corners = [one, other].map(|triangle| {
                    let points = triangles[triangle as usize];
                    triangle * 3 + u32::from(points[0] != end) * (1 + u32::from(points[1] != end))
                });
                let [from, to] = corners.map(|corner| last(&mut leads, corner));
                leads[from as usize] = to;
            }
        }
        let out: Vec<_> = (0..triangles.len() as u32).map(|triangle| self.outwards(triangle)).collect();
        let mut sums = vec![Vec3::ZERO; leads.len()];
        for (number, out) in out.iter().enumerate() {
            let Some(out) = *out else { continue };
            let places = triangles[number].map(|point| self.mesh.points[point as usize]);
            for i in 0..3 {
                let [one, other] = [1, 2].map(|on| places[(i + on) % 3] - places[i]);
                let angle = one.cross(other).length().atan2(one.dot(other));
                let sum = &mut sums[last(&mut leads, (number * 3 + i) as u32) as usize];
                *sum = *sum + out * angle;
            }
        }
        let mut mean = |corner: usize, out: Vec3| sums[last(&mut leads, corner as u32) as usize].unit().unwrap_or(out);
        let all = out.iter().enumerate();
        all.map(|(number, out)| out.map(|out| [0, 1, 2].map(|i| mean(number * 3 + i, out)))).collect()
    }

    /// The direction out of the body on a small flat face. The triangle tells the side only: a thin one has no exact
    /// direction of its own.
    fn outwards(&self, triangle: u32) -> Option<Vec3> {
        let surface = self.mesh.surfaces[triangle as usize] as usize;
        let Surface::Plane { frame } = &self.shapes.surfaces[surface] else { return None };
        let [a, b, c] = self.mesh.triangles[triangle as usize].map(|corner| self.mesh.points[corner as usize]);
        let side = (b - a).cross(c - a).dot(frame.z);
        self.small[surface].then_some(if side < 0.0 { -frame.z } else { frame.z })
    }
}

/// All sides of the triangles of a mesh, the smaller corner first, each with the number of its triangle. Sorted.
pub(crate) fn sides(mesh: &Mesh) -> Vec<([u32; 2], u32)> {
    let mut sides = Vec::with_capacity(mesh.triangles.len() * 3);
    for (number, corners) in (0u32..).zip(&mesh.triangles) {
        for i in 0..3 {
            let (from, to) = (corners[i], corners[(i + 1) % 3]);
            sides.push(([from.min(to), from.max(to)], number));
        }
    }
    sides.sort_unstable();
    sides
}

/// The point to which `at` leads in the end. The way there gets shorter for the next time.
fn last(leads: &mut [u32], mut at: u32) -> u32 {
    while leads[at as usize] != at {
        let next = leads[at as usize];
        leads[at as usize] = leads[next as usize];
        at = next;
    }
    at
}
