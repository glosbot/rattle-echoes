// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges of two bodies that run along one curve.
//!
//! The end of a rod, a chamfer around a corner: such an edge is a curve in which two surfaces meet, and every body
//! follows it with points of its own. Where a second body goes on from there with another surface, a cylinder at the end
//! of a cone for example, its edge follows the same curve with other points, and slivers stay between the two. So the
//! edges of both get the points of both.
//!
//! A line runs on from such a point to the other end of its face, see `refine`, and there it can be new to a body again.

use super::bounds::{Bounds, Tree};
use super::refine::{Given, with_points};
use crate::Mesh;
use geom::Surface;
use num::Vec3;

/// An edge between two surfaces, not both flat.
struct Rim {
    /// The side `k` of this triangle.
    triangle: u32,
    k: usize,
    ends: [Vec3; 2],
    surfaces: [u32; 2],
}

/// Gives the edges of all bodies the points of each other where they run along the same curve. A body in `made` stands
/// for the one in `bodies`.
pub fn match_rims(surfaces: &[Surface], bodies: &[&Mesh], made: &mut [Option<Mesh>], tolerance: f64) {
    // Points can go to and fro between two bodies that meet in several edges, but only a few times.
    for _ in 0..4 {
        if !match_once(surfaces, bodies, made, tolerance) {
            return;
        }
    }
}

/// Has it changed anything?
fn match_once(surfaces: &[Surface], bodies: &[&Mesh], made: &mut [Option<Mesh>], tolerance: f64) -> bool {
    let all: Vec<&Mesh> = bodies.iter().zip(&*made).map(|(body, new)| new.as_ref().unwrap_or(body)).collect();
    let bounds: Vec<Bounds> = all.iter().map(|mesh| Bounds::of(&mesh.points).grown(4.0 * tolerance)).collect();
    let mut found: Vec<Vec<(Rim, Vec<Vec3>)>> = bodies.iter().map(|_| Vec::new()).collect();
    for (i, own) in bounds.iter().enumerate() {
        let near: Vec<Bounds> = (0..i).chain(i + 1..bounds.len()).map(|j| bounds[j]).filter(|b| b.meets(own)).collect();
        if !near.is_empty() {
            found[i] = rims(all[i], surfaces, &near).into_iter().map(|rim| (rim, Vec::new())).collect();
        }
    }
    for i in 0..found.len() {
        for j in i + 1..found.len() {
            if let Ok([own, other]) = found.get_disjoint_mut([i, j])
                && bounds[i].meets(&bounds[j])
            {
                exchange(surfaces, own, other, tolerance);
            }
        }
    }
    let given = |(rim, mut points): (Rim, Vec<Vec3>)| {
        points.sort_by(|a, b| rim.along(*a).total_cmp(&rim.along(*b)));
        points.dedup_by(|a, b| (*a - *b).length() <= 4.0 * tolerance);
        if points.is_empty() { None } else { Some(Given { triangle: rim.triangle, k: rim.k, points }) }
    };
    let changed = |(mesh, rims): (&&Mesh, Vec<(Rim, Vec<Vec3>)>)| {
        let given: Vec<Given> = rims.into_iter().filter_map(given).collect();
        if given.is_empty() { None } else { with_points(mesh, surfaces, given, tolerance) }
    };
    let changed: Vec<Option<Mesh>> = all.iter().zip(found).map(changed).collect();
    let is_new = changed.iter().any(Option::is_some);
    for (made, changed) in made.iter_mut().zip(changed) {
        if changed.is_some() {
            *made = changed;
        }
    }
    is_new
}

/// The edges of a body between two surfaces in some regions.
fn rims(mesh: &Mesh, surfaces: &[Surface], regions: &[Bounds]) -> Vec<Rim> {
    // From the lower to the higher point: the triangle and its side.
    let mut sides: Vec<([u32; 2], u32, usize)> = Vec::new();
    let tree = Tree::new(regions.iter().enumerate().map(|(i, &region)| (i as u32, region)).collect());
    let mut met = Vec::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let ends = [a, b].map(|corner| mesh.points.get(corner as usize));
            let [Some(&from), Some(&to)] = ends else { continue };
            met.clear();
            tree.find(&Bounds::of(&[from, to]), &mut met);
            if !met.is_empty() {
                sides.push(([a.min(b), a.max(b)], i as u32, k));
            }
        }
    }
    sides.sort_unstable();
    let is_flat = |surface: u32| matches!(surfaces.get(surface as usize), None | Some(Surface::Plane { .. }));
    let mut found = Vec::new();
    for pair in sides.windows(2) {
        let [(ends, triangle, k), (others, other, _)] = [pair[0], pair[1]];
        let own = [triangle, other].map(|t| mesh.surfaces[t as usize]);
        if ends == others && own[0] != own[1] && !(is_flat(own[0]) && is_flat(own[1])) {
            let t = mesh.triangles[triangle as usize];
            let ends = [t[k], t[(k + 1) % 3]].map(|corner| mesh.points[corner as usize]);
            found.push(Rim { triangle, k, ends, surfaces: own });
        }
    }
    found
}

/// The edges of two bodies get each other's points.
fn exchange(surfaces: &[Surface], own: &mut [(Rim, Vec<Vec3>)], other: &mut [(Rim, Vec<Vec3>)], tolerance: f64) {
    // A curve is away from the edge between two of its points by less than half of its length.
    let reach = |rim: &Rim| Bounds::of(&rim.ends).grown((rim.ends[1] - rim.ends[0]).length() / 2.0);
    let tree = Tree::new(other.iter().enumerate().map(|(i, rim)| (i as u32, reach(&rim.0))).collect());
    let is_on = |rim: &Rim, p: Vec3| {
        rim.surfaces.iter().all(|&surface| {
            surfaces.get(surface as usize).is_some_and(|surface| surface.nearest(p).distance.abs() <= 2.0 * tolerance)
        })
    };
    let mut near = Vec::new();
    for (rim, points) in own {
        near.clear();
        tree.find(&reach(rim), &mut near);
        near.sort_unstable();
        for &i in &near {
            let (second, others) = &mut other[i as usize];
            let for_own = second.ends.map(|p| rim.has(p, tolerance).then_some(p));
            let for_other = rim.ends.map(|p| second.has(p, tolerance).then_some(p));
            if for_own.iter().chain(&for_other).all(|p| p.is_none())
                || !rim.ends.iter().chain(&second.ends).all(|&p| is_on(rim, p) && is_on(second, p))
            {
                continue;
            }
            points.extend(for_own.iter().flatten());
            others.extend(for_other.iter().flatten());
        }
    }
}

impl Rim {
    /// Where a point is along the edge, from 0 to 1.
    fn along(&self, p: Vec3) -> f64 {
        let way = self.ends[1] - self.ends[0];
        (p - self.ends[0]).dot(way) / way.dot(way)
    }

    /// Is a point of the same curve between the two ends?
    fn has(&self, p: Vec3, tolerance: f64) -> bool {
        let [from, to] = self.ends;
        let along = self.along(p);
        let aside = (p - from - (to - from) * along).length();
        let is_between = along > 0.0 && along < 1.0 && aside < (to - from).length() / 2.0;
        is_between && self.ends.iter().all(|&end| (p - end).length() > 4.0 * tolerance)
    }
}
