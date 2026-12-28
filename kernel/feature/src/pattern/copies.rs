// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Copies of whole bodies.

use super::places::begins_with_original;
use crate::checks::finite;
use crate::moved::store;
use crate::{mirror, moved, scale};
use body::exact::{self, Edge, Face, Loop, Side};
use body::{Body, Border, Shapes, Topology, faces, join, measure, topology};
use geom::{Frame, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::collections::BTreeMap;

/// The body at each place, one by one, in the order of the list. For solids and surface bodies.
pub fn copies(shapes: &mut Shapes, body: &Body, places: &[Matrix]) -> Result<Vec<Body>> {
    places.iter().map(|place| copy(shapes, body, place)).collect()
}

/// All bodies at all places as one body. Copies that do not touch stay pieces of it.
pub fn joined(shapes: &mut Shapes, bodies: &[&Body], places: &[Matrix]) -> Result<Body> {
    begins_with_original(places)?;
    let mut all = Vec::with_capacity(bodies.len() * places.len());
    for body in bodies {
        all.extend(copies(shapes, body, places)?);
    }
    join(shapes, &all.iter().collect::<Vec<_>>())
}

/// A solid together with its mirror image at the x-y plane of a frame, as one body: there is no wall between them where
/// they meet in the plane, and where the solid reaches through it both cover the same room once. Beside the plane they
/// stay two pieces.
pub fn mirrored(shapes: &mut Shapes, body: &Body, plane: &Frame) -> Result<Body> {
    joined(shapes, &[body], &[Matrix::IDENTITY, mirror(plane)?])
}

/// `moved`, and where a round body becomes so large that its facets are too coarse, with new ones.
pub(super) fn copy(shapes: &mut Shapes, body: &Body, place: &Matrix) -> Result<Body> {
    let flat = |number: &u32| matches!(shapes.surfaces.get(*number as usize), Some(Surface::Plane { .. }) | None);
    let size = place.even_scale().filter(|_| finite(place.origin)).map_or(1.0, f64::abs);
    if size <= 1.0 + 1e-9 || body.mesh.surfaces.iter().all(flat) {
        return moved(shapes, body, place);
    }
    let large = larger(shapes, body, size)?;
    let rest = Matrix { x: place.x / size, y: place.y / size, z: place.z / size, origin: place.origin };
    moved(shapes, &large, &rest)
}

/// The body `size` times as large, seen from the origin, cut into facets anew.
fn larger(shapes: &mut Shapes, body: &Body, size: f64) -> Result<Body> {
    let parts = topology(shapes, body)?;
    let grown = scale(Vec3::ZERO, size)?;
    let lost = || Error::broken("a surface or an edge does not follow its body");
    let mut whole = tables(shapes, &parts);
    whole.solid = body.solid;
    for face in &mut whole.faces {
        face.surface = face.surface.moved(&grown).ok_or_else(lost)?;
    }
    for edge in &mut whole.edges {
        edge.curve = edge.curve.moved(&grown).ok_or_else(lost)?;
    }
    whole.corners.iter_mut().for_each(|corner| *corner = *corner * size);
    let result = faces::body(shapes, &whole)?;
    // The curves where two surfaces touch without a corner go along.
    let mut numbers = BTreeMap::new();
    for face in &parts.faces {
        let surface = shapes.surfaces[face.surface as usize].moved(&grown).ok_or_else(lost)?;
        numbers.insert(face.surface, shapes.number(surface));
    }
    for border in shapes.borders.clone() {
        if let [Some(a), Some(b)] = border.surfaces.map(|old| numbers.get(&old)) {
            let curve = border.curve.moved(&grown).ok_or_else(lost)?;
            store(shapes, Border { surfaces: [*a.min(b), *a.max(b)], curve });
        }
    }
    let [before, after] = [measure(shapes, body)?, measure(shapes, &result)?];
    let (area, volume) = (before.area * size * size, before.volume * size.powi(3));
    if (after.area - area).abs() > 1e-5 * area || (after.volume - volume).abs() > 1e-5 * volume {
        return Err(Error::broken(format!(
            "a body {size} times as large has the volume {}, not {volume}",
            after.volume
        )));
    }
    Ok(result)
}

/// Faces, edges and corners as a file has them. They keep their numbers; closed edges get a corner behind the others.
pub(super) fn tables(shapes: &Shapes, parts: &Topology) -> exact::Body {
    let mut whole = exact::Body { corners: parts.corners.clone(), ..exact::Body::default() };
    for edge in &parts.edges {
        let [start, end] = edge.corners.unwrap_or_else(|| {
            whole.corners.push(edge.curve.start_point());
            [whole.corners.len() as u32 - 1; 2]
        });
        whole.edges.push(Edge { curve: edge.curve.clone(), start, end });
    }
    let side = |&(edge, backwards): &(u32, bool)| Side { edge, forward: !backwards };
    for face in &parts.faces {
        let loops = face.loops.iter().map(|border| Loop::Edges(border.edges.iter().map(side).collect())).collect();
        whole.faces.push(plain(shapes.surfaces[face.surface as usize].clone(), face.reversed, loops));
    }
    whole
}

pub(super) fn plain(surface: Surface, flipped: bool, loops: Vec<Loop>) -> Face {
    Face { name: String::new(), color: None, surface, flipped, loops }
}
