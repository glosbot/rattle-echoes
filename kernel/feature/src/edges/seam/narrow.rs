// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that are narrower than the rounding of a sharp edge beside them.

use super::super::SAME;
use super::super::site::{Sight, Sights};
use body::{Shapes, Topology};
use geom::{Frame, Surface};
use num::{Error, Matrix, Result, Vec3};

/// How far from the edge a ball touches the two sides of a corner: r tan(a / 2), where a is the turn from side to side.
pub(super) fn width(out: [Vec3; 2], radius: f64) -> f64 {
    let [one, other] = out;
    radius * one.cross(other).length() / (1.0 + one.dot(other))
}

/// Does an outer edge need more of a flat face than there is, while an inner edge of that face is rounded in the same
/// step?
///
/// The ball of a straight edge between two flat faces touches each of them at the same distance from the edge all along
/// it. When the whole face is nearer than that, the ball touches it nowhere: its rounding has no place to end, and
/// nothing of the face is left for the ball of the inner edge to rest on.
///
/// It says so only where it is certain: the other face is flat as well, and no face around it rises above it. Under a
/// step the ball might find a place that is nearer.
pub(super) fn swallowed(shapes: &Shapes, topology: &Topology, edges: &[(u32, f64)]) -> Result<bool> {
    let mut sights = Sights::new(shapes, topology);
    let mut known = Vec::new();
    for (number, radius) in edges {
        let edge = &topology.edges[*number as usize];
        let middle = (edge.curve.start + edge.curve.end) / 2.0;
        known.push((*number, *radius, edge, sights.at(*number, middle)?));
    }
    for (number, radius, edge, sight) in known.iter().filter(|(.., sight)| sight.outer()) {
        for (side, face) in edge.faces.iter().enumerate() {
            let inner = |sight: &Sight, faces: &[u32]| !sight.outer() && faces.contains(face);
            if !known.iter().any(|(_, _, beside, sight)| inner(sight, &beside.faces)) {
                continue;
            }
            let at = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
            let near = Place { topology, frame: frame(at, sight, side)? };
            let far = Place { topology, frame: frame(at, sight, 1 - side)? };
            let straight = near.reach([*number])?.iter().all(|(low, high)| low.max(-high) > -SAME);
            if straight
                && near.reach(border(topology, *face))?[0].1 + SAME < width(sight.out, *radius)
                && near.is_level(shapes, *face)?
                && far.is_level(shapes, edge.faces[1 - side])?
                && far.nothing_above(edge.faces[1 - side])?
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The numbers of the edges around a face.
fn border(topology: &Topology, face: u32) -> impl Iterator<Item = u32> {
    topology.faces[face as usize].loops.iter().flat_map(|border| &border.edges).map(|(edge, _)| *edge)
}

/// At the edge, x into the face on one side and z out of the body there.
fn frame(at: Vec3, sight: &Sight, side: usize) -> Result<Frame> {
    Frame::new(at, sight.out[side], sight.into[side]).ok_or_else(|| Error::broken("an edge has no direction"))
}

/// A body seen from one of its edges.
struct Place<'a> {
    topology: &'a Topology,
    frame: Frame,
}

impl Place<'_> {
    /// The least and the most that these edges reach along x and along z.
    fn reach(&self, edges: impl IntoIterator<Item = u32>) -> Result<[(f64, f64); 2]> {
        let Frame { x, y, z, .. } = self.frame;
        let axis = |way: Vec3| Vec3::new(way.dot(x), way.dot(y), way.dot(z));
        let origin = self.frame.local(Vec3::ZERO);
        let matrix = Matrix { x: axis(Vec3::X), y: axis(Vec3::Y), z: axis(Vec3::Z), origin };
        let mut reach = [(f64::INFINITY, f64::NEG_INFINITY); 2];
        for edge in edges {
            let curve = self.topology.edges[edge as usize].curve.moved(&matrix);
            let (low, high) = curve.ok_or_else(|| Error::broken("an edge cannot be moved"))?.bounds();
            for (range, (low, high)) in reach.iter_mut().zip([(low.x, high.x), (low.z, high.z)]) {
                *range = (range.0.min(low), range.1.max(high));
            }
        }
        Ok(reach)
    }

    /// Does the face lie in the plane z = 0? A spline surface does where the border and the centre of the face do.
    fn is_level(&self, shapes: &Shapes, face: u32) -> Result<bool> {
        let known = &self.topology.faces[face as usize];
        Ok(match shapes.surfaces[known.surface as usize] {
            Surface::Plane { .. } => true,
            Surface::Spline(_) => {
                let (low, high) = self.reach(border(self.topology, face))?[1];
                low > -SAME && high < SAME && self.frame.local(known.centre).z.abs() < SAME
            }
            _ => false,
        })
    }

    /// Do the faces around this one stay below z = 0?
    fn nothing_above(&self, face: u32) -> Result<bool> {
        let beside = border(self.topology, face).flat_map(|edge| &self.topology.edges[edge as usize].faces);
        Ok(self.reach(beside.flat_map(|face| border(self.topology, *face)))?[1].1 < SAME)
    }
}
