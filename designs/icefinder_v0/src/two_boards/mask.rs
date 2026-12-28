// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The black mask that lies on the diffuser and keeps the light where it belongs: a ring, crossed by six bridges, and
//! the iceberg.

use super::TwoBoards;
use super::diffuser::{noted, one_piece, optical_height};
use crate::flat::{Ray, Span, both_sides, polar};
use crate::parts::prism;
use crate::solids::{Bench, height};
use cad::*;

/// Tools reach so far past what they cut.
const PAST: f64 = 0.1;

/// Makes the mask for a diffuser of that thickness. The component is only needed for the outline of the iceberg, which
/// has to be drawn.
pub fn mask(bench: &Bench, component: &Component, plan: &TwoBoards, thickness: f64) -> Result<BRepBody> {
    let mask = plan.at("optics.mask")?;
    let [_, bright] = optical_height(plan, thickness)?;
    let [rear, front] = mask.span("z")?;
    let through = [rear - PAST, front + PAST];
    let outer = mask.number("R_od")?;
    let body = bench.post([0.0, 0.0], outer, [rear, front])?;

    let light = ring_of_light(bench, plan, through, [bright, front + 2.0 * PAST])?;
    bench.cut(&body, &light)?;
    let outline = mask.outline("iceberg_aperture_xy")?;
    bench.cut(&body, &prism(bench, component, &outline, through, "IF0 mask iceberg tool")?)?;

    let holes = mask.at("peg_holes")?;
    for degrees in holes.numbers("deg")? {
        let z = [rear - PAST, holes.number("z.1")?];
        let hole = bench.post(polar(holes.number("R")?, degrees), holes.number("d")? / 2.0, z)?;
        bench.cut(&body, &hole)?;
    }

    // The rim of the diffuser takes the place of the lower outer edge.
    let rim = plan.at("optics.diffuser.support")?;
    let edge = [rim.number("rim_R.0")?, outer + PAST];
    bench.cut(&body, &bench.ring(edge, [rear - PAST, rim.number("rim_top")?])?)?;

    height(&body)?;
    noted(&body)?;
    one_piece(&body, "mask plate")?;
    Ok(body)
}

/// What the opening for the ring of lights takes away. The bridges stay; they lie on the diffuser.
fn ring_of_light(bench: &Bench, plan: &TwoBoards, through: Span, bridge: Span) -> Result<BRepBody> {
    let mask = plan.at("optics.mask")?;
    let [inner, outer] = mask.span("ring_aperture_R")?;
    let ring = bench.ring([inner, outer], through)?;
    let bridges = mask.at("bridges")?;
    let s = both_sides(bridges.number("w")? / 2.0);
    for degrees in bridges.numbers("deg")? {
        bench.cut(&ring, &bench.block(Ray::at(degrees), [inner - 0.5, outer + 0.5], s, bridge)?)?;
    }
    Ok(ring)
}
