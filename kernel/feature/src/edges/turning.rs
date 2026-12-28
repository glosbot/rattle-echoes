// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners of the body at which an outer edge of a step meets an inner one.

use super::site::Sight;
use super::{agree, missing};
use body::{Shapes, Topology};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// A face whose normal has no larger part than this along an edge does not stand across it.
const ALONG: f64 = 1e-3;

/// What kind of corner it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    /// The two edges end at faces across: three faces, or more, and a turn of the way.
    Across,
    /// The two edges are one smooth line, and a raised part of the body begins at its height.
    Raised,
    /// The same, but the face between the two only touches the raised part. No ball ends in a gap of that kind.
    Gap,
    /// The two faces of an edge go on into each other there, and behind that place the edge is on the other side.
    Smooth,
}

/// A corner with an outer edge and an inner one of the same step.
pub(super) struct Turning {
    pub kind: Kind,
    place: Vec3,
    /// How many edges and faces of the body meet there.
    count: [usize; 2],
    agree: bool,
    /// Outer edges, inner edges and one of both kinds in the same step.
    three: bool,
}

impl Turning {
    /// `edges` are the two edges, which have this corner in common.
    pub fn new(shapes: &Shapes, topology: &Topology, corner: u32, edges: [u32; 2]) -> Result<Turning> {
        let mut away = [Vec3::ZERO; 2];
        let mut smooth = false;
        for (away, edge) in away.iter_mut().zip(edges) {
            let known = &topology.edges[edge as usize];
            let first = known.corners.is_some_and(|ends| ends[0] == corner);
            let at = if first { known.curve.start } else { known.curve.end };
            let along = known.curve.curve.tangent(at).ok_or_else(|| Error::broken("an edge stands still"))?;
            *away = if first == (known.curve.end >= known.curve.start) { along } else { -along };
            smooth |= Sight::new(shapes, topology, edge, at)?.smooth();
        }
        let here = topology.edges.iter().filter(|edge| edge.corners.is_some_and(|ends| ends.contains(&corner)));
        let (mut count, mut faces) = (0, BTreeSet::new());
        for edge in here {
            count += 1;
            faces.extend(edge.faces.iter().copied());
        }
        let agree = agree(away[0], -away[1]);
        let place = topology.corners[corner as usize];
        let beside = |face: &u32| edges.iter().any(|edge| topology.edges[*edge as usize].faces.contains(face));
        let along = |face: &u32| {
            let surface = &shapes.surfaces[topology.faces[*face as usize].surface as usize];
            let foot = surface.nearest(place);
            surface.normal(foot.u, foot.v).is_some_and(|normal| normal.dot(away[0]).abs() < ALONG)
        };
        let kind = match (smooth, agree) {
            (true, _) => Kind::Smooth,
            (_, true) if faces.iter().filter(|face| !beside(face)).any(along) => Kind::Gap,
            (_, true) => Kind::Raised,
            _ => Kind::Across,
        };
        Ok(Turning { kind, place, count: [count, faces.len()], agree, three: false })
    }

    /// An error where nobody can end a rounding: in a gap without an angle, and where the edge itself has none.
    pub fn check(&self) -> Result<()> {
        match self.kind {
            Kind::Across | Kind::Raised => Ok(()),
            Kind::Gap | Kind::Smooth => Err(self.missing()),
        }
    }

    /// The refusal of a corner with a third edge of the step.
    pub fn of_three(self) -> Error {
        Turning { three: true, ..self }.missing()
    }

    fn missing(&self) -> Error {
        missing(&format!("a corner where a bevel or rounding inside meets one outside, {}", self.text()))
    }

    /// Where the corner is and what meets there, for the message of a refusal.
    fn text(&self) -> String {
        // Adding 0 takes the sign from a 0.
        let [x, y, z] = [self.place.x, self.place.y, self.place.z].map(|size| (size * 1e4).round() / 1e4 + 0.0);
        let [edges, faces] = self.count;
        let line = if self.agree { "go on in one direction" } else { "meet at an angle" };
        let kind = match self.kind {
            Kind::Across => "case a: each of them ends at a face across",
            Kind::Raised => "case b: they are one line, and a raised part of the body begins there",
            Kind::Gap => {
                "case b with a gap: they are one line, and the face between them only touches the raised part, with an \
                 angle of 0, so that no ball ends there"
            }
            Kind::Smooth => {
                "case c: the two faces of an edge go on into each other there, and the rounding would become infinitely \
                 narrow"
            }
        };
        let kind = if self.three { format!("{kind}; a third edge of the step ends there, too") } else { kind.into() };
        format!(
            "at ({x:.4}, {y:.4}, {z:.4}), where {edges} edges and {faces} faces meet and the two edges {line}; {kind}"
        )
    }
}

/// Does an inner edge meet an outer one at an angle, so that each of them ends at the third face?
pub(super) fn across(shapes: &Shapes, topology: &Topology, edges: &[u32]) -> Result<bool> {
    let mut ends = Vec::new();
    for &edge in edges {
        let known = &topology.edges[edge as usize];
        let outer = Sight::new(shapes, topology, edge, (known.curve.start + known.curve.end) / 2.0)?.outer();
        ends.extend(known.corners.into_iter().flatten().map(|corner| (corner, edge, outer)));
    }
    for (number, (corner, edge, outer)) in ends.iter().enumerate() {
        for (_, other, _) in ends[..number].iter().filter(|other| other.0 == *corner && other.2 != *outer) {
            if Turning::new(shapes, topology, *corner, [*edge, *other])?.kind == Kind::Across {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
