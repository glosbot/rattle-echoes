// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use body::{Body, Shapes, Topology};
use num::Result;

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

/// The size of a bevel. Distances are measured in millimetres on the faces, square to the edge, and are larger than 0.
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
        /// Between the first face and the bevel, inside of the body, in radians. The bevel has to reach the second
        /// face: this and the angle between both faces are less than half a turn together.
        angle: f64,
        /// The first distance lies on the second face of the edge.
        flipped: bool,
    },
}

/// Bevels edges of a body, all bevels of a step at once. Outer edges lose material and inner ones get some. Where three
/// bevels meet in a corner, a flat face joins them. Bevels that overlap take away together what each of them takes away
/// alone. Both are chosen; not compared with Fusion.
///
/// The edges are lines and circles between faces that are straight across them. A size may use up a corner radius or a
/// face completely. A bevel whose end lies beyond its face is refused, and with it the whole step.
pub fn chamfer(shapes: &mut Shapes, body: &Body, topology: &Topology, bevels: &[Bevel]) -> Result<Body> {
    edges::bevel(shapes, body, topology, bevels)
}
