// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where two solids touch.

use super::bodies::{broken, solid};
use super::bounds::{Bounds, Tree};
use super::grid::share;
use super::part::picked;
use super::shape::normal;
use super::{TOLERANCE, TOUCHING};
use crate::measure::{self, Ground, settle};
use crate::{Body, Mesh, Shapes};
use num::{Result, Vec3};
use std::collections::BTreeMap;

/// Where two solids touch that share no room: the parts of `a`'s faces that lie on faces of `b`, as a surface body on the
/// surfaces of `a`. Its area is how much of them touches.
///
/// It is empty when the two are apart, and when they meet only in a line or a point, as a ball and the table under it.
/// A straight side of its border has a point in its middle, so that nobody takes a corner of a polygon for an arc.
///
/// Faces touch up to a gap of 2e-6 mm, the largest that `join` closes; see [`TOLERANCE`](super::TOLERANCE).
pub fn contact(shapes: &Shapes, a: &Body, b: &Body) -> Result<Body> {
    let (a, b) = (solid(shapes, "touch", "the first body", a)?, solid(shapes, "touch", "the second body", b)?);
    let shared = share(&shapes.surfaces, &[a, b], TOLERANCE);
    let [a, b] = [(a, &shared[0]), (b, &shared[1])].map(|(old, new)| new.as_ref().unwrap_or(old));
    let mesh = super::touching(&shapes.surfaces, a, b).map_err(broken)?;
    if mesh.triangles.is_empty() {
        return Ok(Body { mesh, solid: false });
    }
    let surface = |number: u32| &shapes.surfaces[number as usize];
    // A facet of a round face can lie in a plane that the face itself touches only along a line
    let tree = measure::Tree::new(b)?;
    let mut kept = Vec::new();
    for (i, corners) in mesh.triangles.iter().enumerate() {
        let own = surface(mesh.surfaces[i]);
        let ends = corners.map(|corner| mesh.points[corner as usize]);
        let middle = (ends[0] + ends[1] + ends[2]) / 3.0;
        let is_near = |p: Vec3| {
            let foot = own.nearest(p);
            let (on, beside) = (own.point(foot.u, foot.v), tree.nearest(p).triangle as usize);
            let other = surface(b.surfaces[beside]);
            let there = other.nearest(on);
            let out = normal(&b.triangles[beside].map(|corner| b.points[corner as usize]));
            // How far the face lies before the other body: only a gap that a join closes is none.
            let gap = (on - other.point(there.u, there.v)).dot(out);
            // A crumb upright between the two faces lies beside a face to which it is square.
            let along = own.normal(foot.u, foot.v).is_none_or(|way| way.dot(out).abs() > 0.5);
            there.distance.abs() <= 10.0 * TOLERANCE && gap <= TOUCHING && along
        };
        if is_near(middle) && ends.iter().all(|&end| is_near((middle + end) / 2.0)) {
            kept.push(i as u32);
        }
    }
    let mut mesh = picked(&mesh, &kept);
    let near = Bounds::of(&mesh.points).grown(TOUCHING);
    let edges = [a, b].map(|solid| Edges::new(shapes, solid, &near));
    settle_crossings(&mut mesh, shapes, &edges);
    let straight = |p: Vec3| edges.iter().any(|edges| edges.at(p).iter().any(|edge| edge.straight));
    halve_straight_sides(&mut mesh, straight);
    Ok(Body { mesh, solid: false })
}

/// The middle of a side is so near to the surfaces of both faces beside it, in millimetres, where it is a straight edge.
/// The chord of a bent one leaves them by up to 0.002 mm; one that does not is too short to matter.
const STRAIGHT: f64 = 1e-7;

/// The sides of the triangles, each with the triangles that have it.
fn sides(mesh: &Mesh) -> BTreeMap<[u32; 2], Vec<usize>> {
    let mut sides: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
    for (t, corners) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (corners[k], corners[(k + 1) % 3]);
            sides.entry([a.min(b), a.max(b)]).or_default().push(t);
        }
    }
    sides
}

/// An edge of a solid between two of its points, with the surfaces of the faces beside it.
struct Edge {
    ends: [Vec3; 2],
    surfaces: [u32; 2],
    straight: bool,
}

/// The edges of a solid beside the sheet, to be found by place.
struct Edges {
    all: Vec<Edge>,
    tree: Tree,
}

impl Edges {
    fn new(shapes: &Shapes, solid: &Mesh, near: &Bounds) -> Edges {
        let corners = |t: usize| solid.triangles[t].map(|corner| solid.points[corner as usize]);
        let mut all = Vec::new();
        for (ends, triangles) in sides(solid) {
            let [one, other] = triangles[..] else { continue };
            let surfaces = [one, other].map(|t| solid.surfaces[t]);
            if surfaces[0] == surfaces[1] || !Bounds::of(&corners(one)).meets(near) {
                continue;
            }
            let ends = ends.map(|corner| solid.points[corner as usize]);
            let middle = (ends[0] + ends[1]) * 0.5;
            let holds = |n: u32| shapes.surfaces[n as usize].nearest(middle).distance.abs() <= STRAIGHT;
            all.push(Edge { ends, surfaces, straight: surfaces.into_iter().all(holds) });
        }
        let boxes = (0..).zip(&all).map(|(i, edge)| (i, Bounds::of(&edge.ends).grown(2.0 * TOUCHING)));
        let tree = Tree::new(boxes.collect());
        Edges { all, tree }
    }

    /// The edges through a point.
    fn at(&self, p: Vec3) -> Vec<&Edge> {
        let mut found = Vec::new();
        self.tree.find(&Bounds::of(&[p]), &mut found);
        found.sort_unstable();
        let on = |edge: &&Edge| {
            let [a, b] = edge.ends;
            let way = b - a;
            let foot = a + way * ((p - a).dot(way) / way.dot(way)).clamp(0.0, 1.0);
            (foot - p).length() <= 2.0 * TOUCHING
        };
        found.into_iter().map(|i| &self.all[i as usize]).filter(on).collect()
    }
}

/// Moves the points in which edges of both solids cross, which lie on the chords of the mesh, to where the exact edges do.
fn settle_crossings(sheet: &mut Mesh, shapes: &Shapes, edges: &[Edges; 2]) {
    let mut borders: BTreeMap<u32, u32> = BTreeMap::new();
    for ([a, b], triangles) in sides(sheet) {
        if let [triangle] = triangles[..] {
            borders.extend([a, b].map(|corner| (corner, sheet.surfaces[triangle])));
        }
    }
    for (point, own) in borders {
        let place = sheet.points[point as usize];
        let [one, other] = [0, 1].map(|i| edges[i].at(place));
        if one.is_empty() || other.is_empty() {
            continue;
        }
        let mut numbers: Vec<u32> = one.iter().chain(&other).flat_map(|edge| edge.surfaces).collect();
        numbers.sort_unstable();
        numbers.dedup();
        // The surface of the sheet first: the others only say where on it
        numbers.retain(|&n| n != own);
        let grounds: Vec<Ground> =
            [own].iter().chain(&numbers).map(|&n| Ground::new(&shapes.surfaces[n as usize])).collect();
        if let Some(exact) = settle(&grounds.iter().collect::<Vec<_>>(), place, 0.0) {
            sheet.points[point as usize] = exact.point;
        }
    }
}

/// Puts a point into the middle of each side of the free border that lies on a straight edge of one of the solids.
///
/// The sheet does not know which other faces have given it its border. The points of the mesh alone cannot tell a polygon
/// with many corners from a round outline; with a point between two corners they can.
fn halve_straight_sides(sheet: &mut Mesh, is_straight: impl Fn(Vec3) -> bool) {
    // What has become of a triangle with several such sides
    let mut parts: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for ([a, b], triangles) in sides(sheet) {
        let [triangle] = triangles[..] else { continue };
        let middle = (sheet.points[a as usize] + sheet.points[b as usize]) * 0.5;
        if !is_straight(middle) {
            continue;
        }
        let parts = parts.entry(triangle).or_insert_with(|| vec![triangle]);
        let has = |t: usize| sheet.triangles[t].contains(&a) && sheet.triangles[t].contains(&b);
        let Some(part) = parts.iter().copied().find(|&t| has(t)) else { continue };
        let point = sheet.points.len() as u32;
        let old = sheet.triangles[part];
        parts.push(sheet.triangles.len());
        sheet.points.push(middle);
        sheet.triangles[part] = old.map(|corner| if corner == b { point } else { corner });
        sheet.triangles.push(old.map(|corner| if corner == a { point } else { corner }));
        sheet.surfaces.push(sheet.surfaces[part]);
    }
}
