// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Runs the programs inside a TrueType font, which move the points of its letters at the size at which they are drawn.
//!
//! Written from the published description of the format, "The TrueType instruction set", whose names stand in capitals in
//! the comments. A font has a program that defines functions ('fpgm'), one that prepares a size ('prep') and one for each
//! letter. They share a list of distances ('cvt ') and work with numbers on a stack.
//!
//! The size is always the one at which a unit of the font is a pixel, in black and white, because that is where Windows,
//! and Fusion with it, takes its exact outlines. Fonts are drawn for much smaller sizes, and most say themselves that
//! nothing is to be done here. The others move a few points, mostly by less than a unit.

mod machine;
mod numbers;
mod points;
mod state;

use super::Result;
use machine::{Machine, Memory};
pub(super) use numbers::{Pair, WHOLE, ratio, stretched};
use state::{State, Zone};

/// How many instructions the programs of a letter may do, those of all its parts together, so that a damaged one cannot
/// keep us busy for ever. The longest one of the fonts of Windows takes a few ten thousand. An instruction that moves
/// all points of a letter counts for more.
pub(super) const MOST_STEPS: usize = 3_000_000;

/// How many points stand behind those of the letter itself.
const CORNERS: usize = 4;

/// The programs of a font, ready to draw letters.
#[derive(Clone, Debug)]
pub(super) struct Programs {
    memory: Memory,
    fpgm: Vec<u8>,
    prep: Vec<u8>,
}

/// What a font says in table 'maxp' about its programs, and its size.
#[derive(Clone, Copy, Debug)]
pub(super) struct Limits {
    /// How many points the font has for its programs alone.
    pub points: usize,
    pub stored: usize,
    pub functions: usize,
    /// How many pixels go on the size of the letters: as many as units.
    pub size: i32,
}

/// The points of a letter for its program. The last four are its corners: where it begins and ends, and its top and bottom.
#[derive(Clone, Debug)]
pub(super) struct Points {
    /// In units of which `scale` 64ths of a pixel make one.
    pub at: Vec<Pair>,
    pub scale: i32,
    /// Where the points stand, in 64ths, when `at` has them only rounded, as at a place of a variable font.
    pub fine: Option<Vec<Pair>>,
    /// How far the program finds the letter stretched in x and in y, each a part of [`WHOLE`]. The corners stay as they are.
    pub stretch: Pair,
    pub on_curve: Vec<bool>,
    /// The number of the last point of each contour.
    pub ends: Vec<usize>,
}

impl Programs {
    /// Runs the programs for the font and for its size.
    ///
    /// `distances` is table 'cvt ' in 64ths of a pixel, `place` the place of a variable font in 16384ths (empty for any
    /// other font).
    pub fn new(fpgm: &[u8], prep: &[u8], distances: Vec<i32>, place: Vec<i32>, limits: Limits) -> Result<Programs> {
        let memory = Memory {
            functions: vec![None; limits.functions],
            added: Vec::new(),
            stored: vec![0; limits.stored],
            distances,
            place,
            own: Zone::own(limits.points),
            state: State::FIRST,
            size: limits.size,
        };
        let mut machine = Machine::new(memory, [fpgm, prep, &[]], Zone::default());
        machine.run(0)?;
        machine.memory.state = State::FIRST;
        machine.run(1)?;
        Ok(Programs { memory: machine.memory, fpgm: fpgm.to_vec(), prep: prep.to_vec() })
    }

    /// Whether the font leaves its letters alone at this size.
    pub fn off(&self) -> bool {
        self.memory.state.off
    }

    /// Runs the program of a letter. The points come back in 64ths of a pixel. `left` says how many steps it may take, at
    /// first [`MOST_STEPS`], and is less by those that it took.
    pub fn run(&self, program: &[u8], points: Points, left: &mut usize) -> Result<Points> {
        let Points { at, scale, fine, stretch, on_curve, ends } = points;
        let mut before: Vec<Pair> =
            fine.unwrap_or_else(|| at.iter().map(|p| p.map(|v| v.wrapping_mul(scale))).collect());
        let drawn = before.len().saturating_sub(CORNERS);
        for place in &mut before[..drawn] {
            *place = stretched(*place, stretch);
        }
        let letter = Zone {
            units: at,
            scale,
            stretch,
            now: before.clone(),
            touched: vec![[false; 2]; before.len()],
            before,
            on_curve,
            ends,
        };
        let mut memory = self.memory.clone();
        memory.state = memory.state.for_a_letter();
        let mut machine = Machine::new(memory, [&self.fpgm, &self.prep, program], letter);
        machine.left = *left;
        machine.run(2)?;
        *left = machine.left;
        let Zone { now, on_curve, ends, .. } = machine.letter;
        Ok(Points { at: now, scale: 1, fine: None, stretch: [WHOLE; 2], on_curve, ends })
    }
}
