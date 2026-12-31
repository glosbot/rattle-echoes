// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where holes go: points of a sketch, distances from edges, the middle of a round edge, a point of an edge or a face.

use super::into;
use crate::Axis;
use crate::checks::near as within;
use body::{Shapes, Topology};
use geom::{Curve, Frame, Surface};
use num::{Error, Result, Vec3};

/// Holes at points of a sketch, drilled against the normal of its plane. The points are in the coordinates of the sketch,
/// as `sketch::Drawing::points` holds them.
pub fn at_points(sketch: &Frame, points: &[Vec3]) -> Vec<Axis> {
    points.iter().map(|p| Axis { origin: sketch.point(*p), direction: -sketch.z }).collect()
}

/// A hole square to a flat face, at a distance in millimetres from each of two straight edges of the face. Distances count
/// into the face; a negative one goes beyond the edge. Refused: a face that is not flat, edges that are not straight, run
/// side by side or do not belong to the face.
pub fn from_edges(shapes: &Shapes, topology: &Topology, face: u32, edges: [(u32, f64); 2]) -> Result<Axis> {
    let (known, surface) = face_of(shapes, topology, face)?;
    let Surface::Plane { frame } = surface else {
        return Err(Error::refused("distances from edges need a flat face"));
    };
    let out = if known.reversed { -frame.z } else { frame.z };
    let mut lines = Vec::new();
    for (edge, distance) in edges {
        let mut sides = known.loops.iter().flat_map(|ring| &ring.edges);
        let Some((_, backwards)) = sides.find(|(own, _)| *own == edge) else {
            return Err(Error::refused(format!("edge {edge} does not belong to face {face}")));
        };
        let Curve::Line { origin, direction } = &topology.edges[edge as usize].curve.curve else {
            return Err(Error::refused(format!("edge {edge} is not straight")));
        };
        if !distance.is_finite() {
            return Err(Error::argument("a distance from an edge is no number"));
        }
        // The face lies on the left of the way around it, seen from outside.
        let way = if *backwards { -*direction } else { *direction };
        let inwards = out.cross(way);
        lines.push((*origin + inwards * distance, way, inwards));
    }
    let [(a, along, _), (b, _, across)] = [lines[0], lines[1]];
    let slant = along.dot(across);
    if slant.abs() < 1e-9 {
        return Err(Error::refused("the two edges run side by side, so their distances give no place"));
    }
    Ok(Axis { origin: a + along * ((b - a).dot(across) / slant), direction: into(out)? })
}

/// A hole in the middle of a round edge, along its axis and into the body. One face beside the edge has to be flat and
/// square to the axis: the hole goes against its normal. Refused for other edges.
pub fn at_centre(shapes: &Shapes, topology: &Topology, edge: u32) -> Result<Axis> {
    let known = edge_of(topology, edge)?;
    let Curve::Circle { frame: ring, .. } = &known.curve.curve else {
        return Err(Error::refused(format!("edge {edge} is no circle and no arc")));
    };
    for &face in &known.faces {
        let (face, surface) = face_of(shapes, topology, face)?;
        if let Surface::Plane { frame } = surface
            && frame.z.cross(ring.z).length() < 1e-9
        {
            let out = if face.reversed { -frame.z } else { frame.z };
            return Ok(Axis { origin: ring.origin, direction: into(out)? });
        }
    }
    Err(Error::refused(format!("no flat face lies square to the axis of edge {edge}")))
}

/// A hole on an edge of a flat face, square to that face. `share` says where: 0 is the start of the edge, 0.5 its middle
/// by length and 1 its end. Refused outside of that, and for a face that is not flat.
pub fn on_edge(shapes: &Shapes, topology: &Topology, face: u32, edge: u32, share: f64) -> Result<Axis> {
    let (known, surface) = face_of(shapes, topology, face)?;
    let Surface::Plane { frame } = surface else {
        return Err(Error::refused("a hole on an edge needs a flat face beside it"));
    };
    if !known.loops.iter().flat_map(|ring| &ring.edges).any(|(own, _)| *own == edge) {
        return Err(Error::refused(format!("edge {edge} does not belong to face {face}")));
    }
    if !(0.0..=1.0).contains(&share) {
        return Err(Error::argument(format!("{share} is no place on an edge: 0 is its start and 1 its end")));
    }
    let piece = &edge_of(topology, edge)?.curve;
    let part = |end: f64| geom::Segment { end, ..piece.clone() };
    let t = match &piece.curve {
        Curve::Line { .. } | Curve::Circle { .. } => piece.start + (piece.end - piece.start) * share,
        _ => {
            // By length: halved until nothing changes any more.
            let (mut low, mut high, wanted) = (piece.start, piece.end, piece.length() * share);
            for _ in 0..60 {
                let middle = (low + high) / 2.0;
                if part(middle).length() < wanted { low = middle } else { high = middle }
            }
            (low + high) / 2.0
        }
    };
    let out = if known.reversed { -frame.z } else { frame.z };
    Ok(Axis { origin: piece.curve.point(t), direction: into(out)? })
}

/// A hole square to a face of any shape, at the point of its surface that is nearest to `near`. On a cylinder it runs
/// towards the axis.
pub fn on_face(shapes: &Shapes, topology: &Topology, face: u32, near: Vec3) -> Result<Axis> {
    let (known, surface) = face_of(shapes, topology, face)?;
    if !within(near) {
        return Err(Error::argument("a hole needs a point with numbers below 1e9 mm"));
    }
    let foot = surface.nearest(near);
    let (origin, normal) = surface.point_and_normal(foot.u, foot.v);
    let normal = normal.ok_or_else(|| Error::refused("the face has no direction at that place"))?;
    Ok(Axis { origin, direction: into(if known.reversed { -normal } else { normal })? })
}

fn edge_of(topology: &Topology, edge: u32) -> Result<&body::Edge> {
    topology.edges.get(edge as usize).ok_or_else(|| Error::argument(format!("the body has no edge {edge}")))
}

fn face_of<'a>(shapes: &'a Shapes, topology: &'a Topology, face: u32) -> Result<(&'a body::Face, &'a Surface)> {
    let known = topology.faces.get(face as usize);
    let known = known.ok_or_else(|| Error::argument(format!("the body has no face {face}")))?;
    let surface = shapes.surfaces.get(known.surface as usize);
    Ok((known, surface.ok_or_else(|| Error::argument("the topology belongs to another table of surfaces"))?))
}
