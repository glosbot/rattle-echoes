// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sculpted bodies.

use crate::Example;
use crate::draw::{block, rod, together};
use echoes_kernel::form::Cage;
use echoes_kernel::{Body, Result, Shapes, Vec3};

mod chair;
mod jug;
mod saddle;
mod table;

pub(super) const ABOUT: &str = "A rough cage of points and flat faces carries a smooth surface, as if a cloth were pulled tight inside of it. One begins \
     with a simple cage, pulls points, divides faces, makes edges sharp, mirrors one half, and the surface follows. The \
     result is an exact body of spline faces, which every other operation takes.";

pub(super) const EXAMPLES: &[Example] = &[jug::EXAMPLE, saddle::EXAMPLE, table::EXAMPLE, chair::EXAMPLE];

/// The variants of this operation, letter by letter as in the list of operations.
const CAGE: &str = "control cage with smooth surface (subdivision): start shapes, pull, divide, crease, mirror";
const EXACT: &str = "as an exact body of spline faces";

/// A cage as one sees it: a cube for each point and a bar for each edge, which ends beside the cubes.
fn bars(shapes: &mut Shapes, cage: &Cage, thickness: f64) -> Result<Body> {
    let half = Vec3::new(1.0, 1.0, 1.0) * thickness;
    let cubes = cage.points.iter().map(|p| block(shapes, *p - half, *p + half));
    let mut all = cubes.collect::<Result<Vec<_>>>()?;
    for [a, b] in cage.edges() {
        let [a, b] = [a, b].map(|i| cage.points[i as usize]);
        let way = b - a;
        let free = 2.3 * thickness / way.length();
        if free < 0.4 {
            all.push(rod(shapes, a + way * free, b - way * free, thickness / 2.0)?);
        }
    }
    together(&all)
}
