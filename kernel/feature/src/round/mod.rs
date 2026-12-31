// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings that are asked for by faces, by a rule, or for a whole body, and not edge by edge.
//!
//! - `rule` names edges: those of a face, between faces, all outer or inner ones.
//! - `between` lets a ball roll between two groups of faces that need not touch. `skin` finds what lies between them.
//! - `chord` finds the radius of a rounding that is given by its width.
//! - `full` puts the round face that touches three groups into the place of the middle one. `three` lets a ball rest on
//!   three surfaces, and `weld` changes the borders around the new faces.
//! - `part` rounds some edges of a chain that goes on, where the ball rolls along ellipses and splines.
//! - `all` rounds every outer edge and corner. `shrunk` moves the faces inwards by the radius, and the ball goes along
//!   what is left.

mod all;
mod between;
mod chord;
mod full;
mod part;
mod rule;
mod shrunk;
mod skin;
mod stitch;
mod three;
mod weld;

pub use all::round_all;
pub use between::round_between;
pub(crate) use chord::resolved;
pub use full::full_round;
pub(crate) use part::rounded;
pub use rule::{Rule, edges_by_rule};

use body::{Body, Topology};
use num::Vec3;

/// Does a place lie on a face, within what its triangles are beside it?
fn on_face(body: &Body, topology: &Topology, face: u32, p: Vec3) -> bool {
    /// In millimetres.
    const BESIDE: f64 = 0.01;
    let near = |t: &u32| {
        let corners = body.mesh.triangles[*t as usize].map(|i| body.mesh.points[i as usize]);
        beside(corners, p) <= BESIDE
    };
    topology.faces[face as usize].triangles.iter().any(near)
}

/// The distance of a place from a triangle.
fn beside([a, b, c]: [Vec3; 3], p: Vec3) -> f64 {
    let normal = (b - a).cross(c - a);
    let sides = [(a, b), (b, c), (c, a)];
    if let Some(up) = normal.unit()
        && sides.iter().all(|(from, to)| (*to - *from).cross(p - *from).dot(normal) >= 0.0)
    {
        return (p - a).dot(up).abs();
    }
    let to_side = |(from, to): &(Vec3, Vec3)| {
        let way = *to - *from;
        let share = ((p - *from).dot(way) / way.dot(way).max(1e-300)).clamp(0.0, 1.0);
        (p - *from - way * share).length()
    };
    sides.iter().map(to_side).fold(f64::INFINITY, f64::min)
}

/// What this module cannot do yet.
fn missing(what: &str) -> num::Error {
    num::Error::missing(what, "feature")
}
