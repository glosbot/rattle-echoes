// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far the edges and triangles of a body lie beside the surfaces of its faces.

use super::check::corners;
use super::ground::Ground;
use crate::{Body, Edge, Shapes, Topology, topology};
use num::{Result, Vec3};

/// So many places of an edge are looked at, and between the two beside the farthest one the farthest place is
/// searched for. A bulge that is narrower than a step can be missed.
const PLACES: u32 = 256;
/// Steps of that search; each takes two thirds of what is left.
const STEPS: u32 = 40;

/// What [`deviation`] found, all in millimetres. A sound body has its edges within 0.001 mm of their faces and its
/// triangles within 0.002 mm of their surfaces.
#[derive(Clone, Debug, PartialEq)]
pub struct Deviation {
    /// For each edge of `topology`, in its order: how far its exact curve lies beside the surfaces of its faces.
    pub edges: Vec<f64>,
    /// How far the triangle that is farthest off lies beside its surface, at its corners, the middles of its sides and
    /// its middle.
    pub triangles: f64,
    /// The number of that triangle in the mesh.
    pub triangle: u32,
}

/// How far edges and triangles lie beside the surfaces that they should be on. A file or a stored border can name a
/// curve for an edge that the two faces beside it do not hold, and a mesh point can lie off its face: `astray` sees
/// only curves of another length, this sees how far off each of them is. It takes the edges of `topology`, so it is
/// `broken` as that one is, above all where a triangle is more than 0.01 mm off.
pub fn deviation(shapes: &Shapes, body: &Body) -> Result<Deviation> {
    let parts = topology(shapes, body)?;
    let grounds: Vec<Ground> = shapes.surfaces.iter().map(Ground::new).collect();
    let off = |surface: u32, p: Vec3| grounds[surface as usize].nearest(p).distance.abs();
    let edges = parts.edges.iter().map(|edge| beside(&parts, edge, &off)).collect();
    let (mut triangles, mut triangle) = (0.0f64, 0u32);
    for number in 0..body.mesh.triangles.len() {
        let [a, b, c] = corners(&body.mesh, number);
        let surface = body.mesh.surfaces[number];
        let places = [a, b, c, (a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0, (a + b + c) / 3.0];
        let worst = places.iter().fold(0.0f64, |worst, &p| worst.max(off(surface, p)));
        if worst > triangles {
            (triangles, triangle) = (worst, number as u32);
        }
    }
    Ok(Deviation { edges, triangles, triangle })
}

/// The largest distance of an edge from the surfaces of its faces.
fn beside(parts: &Topology, edge: &Edge, off: &impl Fn(u32, Vec3) -> f64) -> f64 {
    let surfaces: Vec<u32> = edge.faces.iter().map(|&face| parts.faces[face as usize].surface).collect();
    let curve = &edge.curve;
    let at = |t: f64| {
        let p = curve.curve.point(t);
        surfaces.iter().fold(0.0f64, |worst, &surface| worst.max(off(surface, p)))
    };
    let step = (curve.end - curve.start) / f64::from(PLACES);
    let mut best = (at(curve.start), curve.start);
    for i in 1..=PLACES {
        let t = curve.start + step * f64::from(i);
        let found = at(t);
        if found > best.0 {
            best = (found, t);
        }
    }
    let clamp = |t: f64| t.clamp(curve.start.min(curve.end), curve.start.max(curve.end));
    let (mut low, mut high) = (clamp(best.1 - step.abs()), clamp(best.1 + step.abs()));
    for _ in 0..STEPS {
        let (one, two) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        if at(one) < at(two) {
            low = one;
        } else {
            high = two;
        }
    }
    best.0.max(at((low + high) / 2.0))
}
