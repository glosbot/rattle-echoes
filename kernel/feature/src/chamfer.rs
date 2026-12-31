// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::checks::known;
use body::{Body, Shapes, Topology};
use num::Result;

#[path = "bevel/mod.rs"]
mod bevel;
#[path = "edges/mod.rs"]
pub(crate) mod edges;

/// Edges that are bevelled together.
#[derive(Clone, Debug, PartialEq)]
pub struct Bevel {
    /// Their numbers in the topology of the body, each once in the whole step.
    pub edges: Vec<u32>,
    /// How much is taken away at each of them.
    pub size: BevelSize,
}

/// The size of a bevel. Distances are in millimetres and larger than 0. They go straight from the edge to the place on the
/// face where the bevel ends, square to the edge; so on a face that bends away from the edge the way along the face is a
/// little longer. That is what OpenCascade measures, too.
///
/// The first face is the first one of `Edge::faces`; `flipped` takes the second. Along edges that go on into each other
/// the first distance stays on the same side, and the first of them in the list decides. Both are chosen; not compared
/// with Fusion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BevelSize {
    /// The same distance on both faces.
    Equal(f64),
    /// One distance on each face.
    Two {
        /// The distance on the first face.
        first: f64,
        /// The distance on the second face.
        second: f64,
        /// The first distance lies on the second face of the edge.
        flipped: bool,
    },
    /// A distance and a direction.
    Angle {
        /// The distance on the first face.
        first: f64,
        /// Between the first face, as it leaves the edge, and the bevel, inside of the body, in radians. The bevel has to
        /// reach the second face: this and the angle between both faces are less than half a turn together.
        angle: f64,
        /// The first distance lies on the second face of the edge.
        flipped: bool,
    },
}

/// What stands in a corner where three bevels meet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BevelCorner {
    /// A flat face joins the three places at which two bevels meet on a face.
    #[default]
    Tip,
    /// Nothing: the bevels go on until they cut each other in sharp edges.
    Mitre,
    /// A curved patch between the same three places. It goes on smoothly into each of the three bevels, and their sharp
    /// edges run out in these places. With M where the planes of the bevels cross, and the places A, B and C seen from
    /// there, it holds all M + x·A + y·B + z·C with √x + √y + √z = 1. So it takes a 90th of the block over A, B and C off
    /// the corner of the mitre. The shape is chosen; not compared with Fusion.
    Soft,
}

/// Bevels edges of a body, all bevels of a step at once. Outer edges lose material and inner ones get some. Where three
/// bevels meet in a corner, a flat face joins them. Bevels that overlap take away together what each of them takes away
/// alone. Both are chosen; not compared with Fusion.
///
/// The faces across the end of an edge cut off its bevel: one flat or round face, or several where one edge ends alone in
/// a corner of more faces. Where the edge goes on straight without a bevel, the bevel ends flat, square to the edge.
///
/// The edges are curves of any kind, beside faces of any kind. A size may use up a corner radius or a face completely. A
/// bevel whose end lies beyond its face is refused, and with it the whole step. Where edges go on into each other and
/// their bevels have different sizes, a flat step stands between them, square to the edge.
pub fn chamfer(shapes: &mut Shapes, body: &Body, topology: &Topology, bevels: &[Bevel]) -> Result<Body> {
    chamfer_with(shapes, body, topology, bevels, BevelCorner::Tip)
}

/// The same with another shape of the corners in which three bevels meet.
pub fn chamfer_with(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    bevels: &[Bevel],
    corner: BevelCorner,
) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    bevel::bevel(shapes, body, topology, bevels, corner)
}
