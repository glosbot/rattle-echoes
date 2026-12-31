// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Make a surface larger.

mod mould_parting;
mod pendant_lamps;
mod tank_chute;
mod toboggan;

use crate::{Example, Stage};
use echoes_kernel::{
    Body, Result, Vec3,
    surface::{Beyond, extend},
    topology,
};

pub(super) const ABOUT: &str = "Lets a surface go on beyond its free edges by a length: either in its own shape, so that \
                                an arc goes on as an arc and a ball as a ball, or straight on, smoothly where it ends.";

pub(super) const EXAMPLES: &[Example] =
    &[pendant_lamps::EXAMPLE, toboggan::EXAMPLE, mould_parting::EXAMPLE, tank_chute::EXAMPLE];

/// The surface with those borders longer whose middle passes the test.
fn longer(
    stage: &mut Stage,
    sheet: &Body,
    choose: impl Fn(Vec3) -> bool,
    distance: f64,
    beyond: Beyond,
) -> Result<Body> {
    let known = topology(&stage.shapes, sheet)?;
    let middle = |at: usize| {
        let curve = &known.edges[at].curve;
        curve.curve.point((curve.start + curve.end) / 2.0)
    };
    let edges: Vec<u32> = (0..known.edges.len())
        .filter(|at| known.edges[*at].faces.len() == 1 && choose(middle(*at)))
        .map(|at| at as u32)
        .collect();
    extend(&mut stage.shapes, sheet, &known, &edges, distance, beyond)
}
