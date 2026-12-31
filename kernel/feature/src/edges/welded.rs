// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges of a body that have no length.
//!
//! In the corner of three bevels four surfaces meet in one point: a face, two bevels and the flat face between all of
//! them. The facets of a round bevel cross the others up to 0.002 mm beside that point, so two points of the mesh stand
//! for it, and between them the topology would have an edge whose exact length is nothing but rounding, and what the search
//! for the three points of the flat face leaves, about 0.000002 mm.

use body::{Body, Edge, Shapes, topology};
use num::{Result, Vec3};
use std::collections::BTreeMap;

/// The body with every such edge drawn together to its corner. Where that would harm the mesh, the body stays as it is.
pub(super) fn welded(shapes: &Shapes, body: Body) -> Result<Body> {
    /// An edge this short is none, in millimetres. The limit for a corner beside its edges is ten times as much.
    const NOTHING: f64 = 1e-4;
    /// The facets of two round faces cross each other this close to the exact place, in millimetres.
    const NEAR: f64 = 0.005;
    let known = topology(shapes, &body)?;
    let nothing = |edge: &&Edge| edge.length < NOTHING && edge.corners.is_some();
    if !known.edges.iter().any(|edge| nothing(&edge)) {
        return Ok(body);
    }
    // The steps of the mesh between two surfaces, near to a place
    let mut between: BTreeMap<[u32; 2], Vec<u32>> = BTreeMap::new();
    for (triangle, surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        for k in 0..3 {
            between.entry([triangle[k], triangle[(k + 1) % 3]]).or_default().push(*surface);
        }
    }
    let points = &body.mesh.points;
    let steps = |edge: &Edge, corner: Vec3| -> Vec<[u32; 2]> {
        let mut own: Vec<u32> = edge.faces.iter().map(|face| known.faces[*face as usize].surface).collect();
        own.sort_unstable();
        let is = |ends: &[u32; 2]| {
            let mut found: Vec<u32> =
                [*ends, [ends[1], ends[0]]].iter().filter_map(|ends| between.get(ends)).flatten().copied().collect();
            found.sort_unstable();
            found == own
        };
        let near = |ends: &&[u32; 2]| ends.iter().all(|end| (points[*end as usize] - corner).length() < NEAR);
        between.keys().filter(near).filter(|ends| is(ends)).copied().collect()
    };
    let mut mesh = body.mesh.clone();
    let mut goes: Vec<u32> = (0..mesh.points.len() as u32).collect();
    let find = |goes: &[u32], mut point: u32| {
        while goes[point as usize] != point {
            point = goes[point as usize];
        }
        point
    };
    for edge in known.edges.iter().filter(nothing) {
        let Some([corner, _]) = edge.corners else { continue };
        let place = known.corners[corner as usize];
        for ends in steps(edge, place) {
            let [one, other] = ends.map(|end| find(&goes, end));
            goes[other as usize] = one;
            mesh.points[one as usize] = place;
        }
    }
    (mesh.triangles, mesh.surfaces) = (Vec::new(), Vec::new());
    for (triangle, surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        let [a, b, c] = triangle.map(|point| find(&goes, point));
        if a != b && b != c && c != a {
            mesh.triangles.push([a, b, c]);
            mesh.surfaces.push(*surface);
        }
    }
    // The points that nothing uses any more go away
    let mut number = vec![u32::MAX; mesh.points.len()];
    let mut kept: Vec<Vec3> = Vec::new();
    for point in mesh.triangles.iter_mut().flatten() {
        let new = &mut number[*point as usize];
        if *new == u32::MAX {
            *new = kept.len() as u32;
            kept.push(mesh.points[*point as usize]);
        }
        *point = *new;
    }
    mesh.points = kept;
    Ok(if mesh.check().is_err() { body } else { Body { mesh, ..body } })
}
