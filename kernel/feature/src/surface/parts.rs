// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces of a body as pieces of surfaces with their borders, each by itself.

use body::{Body, Border, Mesh, Shapes, Topology};
use geom::{Curve, Segment, Surface};
use num::Vec3;
use std::collections::BTreeMap;

/// A face that knows its own borders and nothing about its neighbours.
#[derive(Clone, Debug)]
pub(super) struct Part {
    /// It may reach further than the face.
    pub surface: Surface,
    /// The front of the face lies against the normal of the surface.
    pub flipped: bool,
    /// Closed chains of curves. Seen against the normal of the surface, the face lies on their left, flipped or not.
    pub borders: Vec<Vec<Segment>>,
    /// The tip of a cone when it lies inside of the face, which no border says.
    pub tip: Option<Vec3>,
}

/// A face as a part. Its borders are the edges of the topology, in the order of its loops.
pub(super) fn part(shapes: &Shapes, body: &Body, topology: &Topology, face: usize) -> Part {
    let face = &topology.faces[face];
    let surface = shapes.surfaces[face.surface as usize].clone();
    let borders: Vec<Vec<Segment>> = walks(topology, face)
        .iter()
        .map(|walk| {
            let side = |&(edge, backwards): &(u32, bool)| {
                let curve = &topology.edges[edge as usize].curve;
                if backwards { curve.reversed() } else { curve.clone() }
            };
            walk.iter().map(side).collect()
        })
        .collect();
    let tip = tip_inside(&surface, &face.triangles, &body.mesh, &borders);
    Part { surface, flipped: face.reversed, borders, tip }
}

/// The loops of a face as in [`Part::borders`]: the numbers of the edges, each with "walked from its end to its start".
pub(super) fn walks(topology: &Topology, face: &body::Face) -> Vec<Vec<(u32, bool)>> {
    debug_assert!(face.loops.iter().flat_map(|own| &own.edges).all(|(edge, _)| topology.edges.len() > *edge as usize));
    let walk = |own: &body::Loop| -> Vec<(u32, bool)> {
        if face.reversed {
            own.edges.iter().rev().map(|&(edge, backwards)| (edge, !backwards)).collect()
        } else {
            own.edges.clone()
        }
    };
    face.loops.iter().map(walk).collect()
}

/// The tip of a cone when a triangle of the face ends there and no border does.
fn tip_inside(surface: &Surface, triangles: &[u32], mesh: &Mesh, borders: &[Vec<Segment>]) -> Option<Vec3> {
    let tip = tip(surface)?;
    let near = |p: Vec3| (p - tip).length() < 1e-5;
    let mut corners = triangles.iter().flat_map(|&t| mesh.triangles[t as usize]);
    let inside = corners.any(|corner| near(mesh.points[corner as usize]));
    let on_border = borders.iter().flatten().any(|side| near(side.start_point()) || near(side.end_point()));
    (inside && !on_border).then_some(tip)
}

/// Where a cone ends in a point.
pub(super) fn tip(surface: &Surface) -> Option<Vec3> {
    let Surface::Cone { frame, radius, half_angle } = surface else { return None };
    Some(frame.origin - frame.z * (radius / half_angle.tan()))
}

/// The triangles for which `keep` says yes, as a surface body.
pub(super) fn subset(body: &Body, mut keep: impl FnMut(usize) -> bool) -> Body {
    let mut numbers: BTreeMap<u32, u32> = BTreeMap::new();
    let mut mesh = Mesh::default();
    for (i, t) in body.mesh.triangles.iter().enumerate() {
        if keep(i) {
            mesh.triangles.push(t.map(|corner| {
                *numbers.entry(corner).or_insert_with(|| {
                    mesh.points.push(body.mesh.points[corner as usize]);
                    mesh.points.len() as u32 - 1
                })
            }));
            mesh.surfaces.push(body.mesh.surfaces[i]);
        }
    }
    Body { mesh, solid: false }
}

/// Stores curves of free borders that the points of the mesh do not tell, under the number of their one surface, twice:
/// splines, ellipses (a piece of one is not found again), and curves that go on into the next one without a corner. Other
/// lines and circles are found from the points. `free` has the number of the surface and the curve of each free border
/// of a body.
pub(super) fn keep_borders(shapes: &mut Shapes, free: &[(u32, Segment)]) {
    // The ends of each curve with the way that leads into it
    let ends = |curve: &Segment| {
        let way = |t: f64| {
            let way = curve.curve.tangent(t).unwrap_or(Vec3::ZERO);
            if curve.end < curve.start { -way } else { way }
        };
        [(curve.start_point(), way(curve.start)), (curve.end_point(), -way(curve.end))]
    };
    let all: Vec<_> = free.iter().map(|(_, curve)| ends(curve)).collect();
    // `topology` sees a corner from 0.5 on, between facets that turn by up to 0.3 themselves
    let goes_on = |i: usize| {
        let others = (0..free.len()).filter(|j| *j != i && free[*j].0 == free[i].0).flat_map(|j| all[j]);
        others
            .into_iter()
            .any(|(p, way)| all[i].iter().any(|(q, own)| (p - *q).length() < 1e-5 && way.dot(*own) < -(0.9f64.cos())))
    };
    for (i, (surface, curve)) in free.iter().enumerate() {
        if matches!(curve.curve, Curve::Spline(_) | Curve::Ellipse { .. }) || goes_on(i) {
            crate::moved::store(shapes, Border { surfaces: [*surface; 2], curve: curve.clone() });
        }
    }
}
