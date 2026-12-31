// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bevel edges.

mod bearing;
mod emerald;
mod keypad;
mod latch;
mod leaf_box;
mod paperweight;
mod shaft;
mod stopwatch;

use crate::Example;
use echoes_kernel::{
    Body, Result, Shapes, Vec3,
    edge::{Bevel, BevelSize, chamfer},
    topology,
};

pub(super) const ABOUT: &str = "Cuts a flat or cone-shaped slope along the edges that you choose: outer edges lose \
                                material, inner ones get some. The size is one distance, two distances, or a \
                                distance and an angle.";

pub(super) const EXAMPLES: &[Example] = &[
    emerald::EXAMPLE,
    shaft::EXAMPLE,
    keypad::EXAMPLE,
    stopwatch::EXAMPLE,
    bearing::EXAMPLE,
    paperweight::EXAMPLE,
    latch::EXAMPLE,
    leaf_box::EXAMPLE,
];

/// A rule that picks edges by their middle, and the size of their bevel.
type Group<'a> = (&'a dyn Fn(Vec3) -> bool, BevelSize);

/// One step that bevels groups of edges. The first distance of a size lies on the face whose centre `first` accepts.
fn bevel(shapes: &mut Shapes, body: &Body, first: &dyn Fn(Vec3) -> bool, groups: &[Group]) -> Result<Body> {
    let parts = topology(shapes, body)?;
    let mut bevels = Vec::new();
    for (choose, size) in groups {
        let mut sides = [Vec::new(), Vec::new()];
        for (number, edge) in (0..).zip(&parts.edges) {
            if choose(edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0)) {
                let on_second = edge.faces.first().is_some_and(|face| !first(parts.faces[*face as usize].centre));
                sides[usize::from(on_second)].push(number);
            }
        }
        for (edges, flipped) in sides.into_iter().zip([false, true]) {
            let size = match *size {
                BevelSize::Equal(distance) => BevelSize::Equal(distance),
                BevelSize::Two { first, second, .. } => BevelSize::Two { first, second, flipped },
                BevelSize::Angle { first, angle, .. } => BevelSize::Angle { first, angle, flipped },
            };
            if !edges.is_empty() {
                bevels.push(Bevel { edges, size });
            }
        }
    }
    chamfer(shapes, body, &parts, &bevels)
}
