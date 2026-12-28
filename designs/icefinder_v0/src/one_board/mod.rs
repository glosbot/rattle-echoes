// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The first arrangement: one board shaped like a D beside the drawer, with the controller, the USB socket and the MODE
//! switch on it.
//!
//! Two boards took its place, but its plan is still computed and checked before anything is built. Its changes of Lid
//! and shell are built only with `s01_deltas`, its mocks only without `contract03`.

mod board;
mod catalogue;
mod gates;
mod heights;
mod lid;
mod mocks;
mod mounts;
mod obstacles;
mod packing;
mod parts;
mod raster;
mod routes;
mod shell;
mod switch;
mod wires;

use crate::base::Base;
use crate::flat::Xy;
use crate::parameters::PlanNumbers;
use board::Board;
use cad::Result;
use gates::{Checks, Gate, refuse_failed};
use heights::Heights;
pub use mocks::mocks_of_base;
use mounts::Mount;
use obstacles::New;
use packing::{Free, Packing};
use parts::{Part, Side};
use switch::Switch;
use wires::Bridge;

/// The plan of this arrangement.
#[derive(Clone, Debug)]
pub struct OneBoard {
    board: Board,
    switch: Switch,
    mounts: [Mount; 3],
    parts: Vec<Part>,
    bridge: Bridge,
    /// How high parts may be, on the upper and on the lower side.
    heights: [Heights; 2],
    packed: Packing,
}

impl OneBoard {
    /// Finds the place of everything, and stops when a check fails.
    pub fn plan(numbers: &PlanNumbers, base: &Base) -> Result<OneBoard> {
        let (plan, gates) = OneBoard::checked(numbers, base)?;
        refuse_failed(&gates)?;
        Ok(plan)
    }

    fn checked(numbers: &PlanNumbers, base: &Base) -> Result<(OneBoard, Vec<Gate>)> {
        let board = Board::plan(base, numbers.edge_clear)?;
        let switch = Switch::plan(numbers, &board, base)?;
        let mounts = Mount::plan(numbers, &board, &switch, base);
        let parts = parts::place(&board, &switch);
        let bridge = Bridge::plan(numbers, base)?;
        let heights = [Heights::plan(Side::Top, &board, base)?, Heights::plan(Side::Bottom, &board, base)?];
        let around = obstacles::of_base(numbers, base)?;
        let new = New::plan(&mounts, &switch, &bridge, base)?;

        let is_metal = |obstacle: &&obstacles::Obstacle| obstacle.kind == obstacles::Kind::Metal;
        let mut metal: Vec<Vec<Xy>> = around.iter().filter(is_metal).map(|metal| metal.body.outline.clone()).collect();
        let of_steel = parts.iter().filter(|part| matches!(part.kind, parts::Kind::Switch | parts::Kind::Usb));
        metal.extend(of_steel.map(|part| part.body.outline.clone()));
        let free = Free::new(&board, &switch, &mounts, &parts, heights.each_ref());
        let packed = Packing::plan(free, &metal);

        let plan = OneBoard { board, switch, mounts, parts, bridge, heights, packed };
        let gates = Checks { numbers, base, plan: &plan, around: &around, new: &new }.all()?;
        Ok((plan, gates))
    }
}

#[cfg(test)]
mod tests;
