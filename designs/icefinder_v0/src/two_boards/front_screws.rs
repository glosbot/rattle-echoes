// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The three M2 × 4 screws that hold the diffuser, with their inserts in the shell. They only show the space that is
//! kept for them; the parts to buy are not chosen yet.

use super::TwoBoards;
use crate::flat::polar;
use crate::solids::Bench;
use cad::{BRepBody, Result};

/// The head of an M2 pan-head screw.
const HEAD_RADIUS: f64 = 1.9;
/// Its shank.
const SHANK_RADIUS: f64 = 1.0;
/// The hole of the insert, as wide as the core of the thread.
const CORE_RADIUS: f64 = 0.8;

/// The bodies with their names: a screw and its insert for each shoulder.
pub fn front_screws(bench: &Bench, plan: &TwoBoards) -> Result<Vec<(String, BRepBody)>> {
    let diffuser = plan.at("optics.diffuser")?;
    let support = diffuser.at("support")?;
    let head = support.span("head_z")?;
    let insert = support.span("insert_z")?;
    let mut bodies = Vec::new();
    for degrees in diffuser.numbers("locators.deg")? {
        let at = polar(support.number("screw_R")?, degrees);
        let screw = bench.post(at, HEAD_RADIUS, head)?;
        bench.join(&screw, &bench.post(at, SHANK_RADIUS, [head[1] - 0.01, support.number("screw_tip_z")?])?)?;
        let sleeve = bench.post(at, support.number("insert_od")? / 2.0, insert)?;
        bench.cut(&sleeve, &bench.post(at, CORE_RADIUS, [insert[0] - 0.1, insert[1] + 0.1])?)?;
        bodies.push((format!("MOCK_FRONT_SCREW_M2x4_{degrees}"), screw));
        bodies.push((format!("MOCK_FRONT_INSERT_M2_{degrees}"), sleeve));
    }
    Ok(bodies)
}
