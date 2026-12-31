// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners at which more than two of the edges meet that are rounded, or an outer edge and an inner one.

use super::super::site::{Sight, Sights};
use super::super::{agree, missing};
use super::narrow::{swallowed, width};
use body::{Shapes, Topology};
use num::{Error, Result, Vec3};

pub(super) const NO_ROOM: &str = "the roundings that meet at an edge leave nothing of it for its own";

/// What stands against roundings along edges that branch.
pub(super) fn branch(shapes: &Shapes, topology: &Topology, edges: &[(u32, f64)]) -> Result<Error> {
    if crowded(shapes, topology, edges)? {
        return Ok(Error::refused(NO_ROOM));
    }
    Ok(missing("a rounding along edges that branch other than three of the same kind and radius"))
}

/// Is there an edge with no place for its own rounding? Where edges branch, each rounding takes a piece of the edges
/// beside it, and here less than nothing is left of one.
///
/// Assumed: Fusion refuses such edges, too. Four of its records count no rounded edge at such a place. They do not say
/// whether it refused the edges or found none.
pub(super) fn crowded(shapes: &Shapes, topology: &Topology, edges: &[(u32, f64)]) -> Result<bool> {
    let at = |corner: u32| {
        let here = move |edge: &u32| topology.edges[*edge as usize].corners.is_some_and(|ends| ends.contains(&corner));
        edges.iter().filter(move |(edge, _)| here(edge))
    };
    for (edge, _) in edges {
        let known = &topology.edges[*edge as usize];
        let Some(ends) = known.corners else { continue };
        if ends.iter().all(|corner| at(*corner).count() < 3) {
            continue;
        }
        for face in &known.faces {
            let mut taken = 0.0;
            for corner in ends {
                let mut most = 0.0f64;
                for beside in at(corner).filter(|(other, _)| other != edge) {
                    if topology.edges[beside.0 as usize].faces.contains(face) {
                        most = most.max(taken_by(shapes, topology, corner, [(*edge, beside.1), *beside])?);
                    }
                }
                taken += most;
            }
            if taken > known.length {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// What stands against roundings along outer and inner edges that go on into each other, if anything does.
pub(super) fn mixed(shapes: &Shapes, topology: &Topology, edges: &[(u32, f64)]) -> Result<Option<Error>> {
    if swallowed(shapes, topology, edges)? {
        return Ok(Some(Error::refused(
            "the rounding of an outer edge is wider than the face beside it, and leaves nothing of it for the inner edge",
        )));
    }
    let limit = || Error::limit("the rounding of a sharp outer edge takes away most of the inner edge beside it");
    Ok(covered(shapes, topology, edges)?.then(limit))
}

/// Does the rounding of an outer edge take away more than half of an inner edge that is rounded in the same step?
///
/// The rounding of a sharp edge is wide: at 5 degrees it ends 23 times its radius away from the edge. At a corner of
/// that edge it cuts off the face on which the ball of the inner edge has to rest.
///
/// Where something of the face is left, such edges are a `Limit`: nobody can tell whether Fusion refuses them. One of its
/// records says that a step along them rounded none at three radii, but not why. The smallest of the three would leave a
/// quarter of the inner edge. Another record, of a body much like it, counts a single edge in the step.
fn covered(shapes: &Shapes, topology: &Topology, edges: &[(u32, f64)]) -> Result<bool> {
    let mut sights = Sights::new(shapes, topology);
    let mut outer = Vec::new();
    for (edge, _) in edges {
        let curve = &topology.edges[*edge as usize].curve;
        outer.push(sights.at(*edge, (curve.start + curve.end) / 2.0)?.outer());
    }
    for (inner, _) in edges.iter().zip(&outer).filter(|(_, outer)| !**outer) {
        let known = &topology.edges[inner.0 as usize];
        let mut taken = 0.0;
        for corner in known.corners.into_iter().flatten() {
            for (sharp, _) in edges.iter().zip(&outer).filter(|(_, outer)| **outer) {
                let other = &topology.edges[sharp.0 as usize];
                let meets = other.corners.is_some_and(|ends| ends.contains(&corner));
                if meets && other.faces.iter().any(|face| known.faces.contains(face)) {
                    taken += taken_by(shapes, topology, corner, [*inner, *sharp])?;
                }
            }
        }
        if taken > known.length / 2.0 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// How much of the first edge, from a corner on, the rounding of the second one takes on the face between them: up to
/// where the lines cross at which the two roundings end on that face.
fn taken_by(shapes: &Shapes, topology: &Topology, corner: u32, edges: [(u32, f64); 2]) -> Result<f64> {
    let mut ways = [Vec3::ZERO; 2];
    let mut widths = [0.0; 2];
    for (k, (edge, radius)) in edges.into_iter().enumerate() {
        let known = &topology.edges[edge as usize];
        let from_start = known.corners.is_some_and(|ends| ends[0] == corner);
        let at = if from_start { known.curve.start } else { known.curve.end };
        let along = known.curve.curve.tangent(at).ok_or_else(|| Error::broken("an edge stands still"))?;
        ways[k] = if from_start == (known.curve.end >= known.curve.start) { along } else { -along };
        widths[k] = width(Sight::new(shapes, topology, edge, at)?.out, radius);
    }
    if agree(ways[0], -ways[1]) {
        // They are one line, and each keeps to its own part of it
        return Ok(0.0);
    }
    let (sine, cosine) = (ways[0].cross(ways[1]).length(), ways[0].dot(ways[1]));
    Ok(((widths[1] + widths[0] * cosine) / sine).max(0.0))
}
