// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the instructions work on: the points of a letter, and the settings that they share.

use super::numbers::{PIXEL, Pair, Rounding, UNIT, WHOLE};

/// The points of a letter with its contours, or the points that a font keeps for its programs alone.
#[derive(Clone, Debug, Default)]
pub(super) struct Zone {
    /// The points as the font has them, in units of which `scale` 64ths of a pixel make one.
    pub units: Vec<Pair>,
    pub scale: i32,
    /// How far the letter is stretched in x and in y, as a part of another one: [`WHOLE`] when it is not.
    pub stretch: Pair,
    /// The same points in 64ths of a pixel, stretched.
    pub before: Vec<Pair>,
    /// Where they are now, in 64ths of a pixel.
    pub now: Vec<Pair>,
    /// Whether an instruction has moved the point in x and in y.
    pub touched: Vec<[bool; 2]>,
    pub on_curve: Vec<bool>,
    /// The number of the last point of each contour.
    pub ends: Vec<usize>,
}

impl Zone {
    /// The font's own points, all at (0, 0) in the beginning.
    pub fn own(count: usize) -> Zone {
        Zone {
            units: vec![[0; 2]; count],
            scale: 1,
            stretch: [WHOLE; 2],
            before: vec![[0; 2]; count],
            now: vec![[0; 2]; count],
            touched: vec![[false; 2]; count],
            on_curve: vec![true; count],
            ends: Vec::new(),
        }
    }
}

/// The settings that instructions change for those after them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct State {
    /// Distances are measured along this direction,
    pub projection: Pair,
    /// those of the letter before any instruction along this one,
    pub dual: Pair,
    /// and points move along this one.
    pub freedom: Pair,
    /// The cosine between the direction of measuring and the way of the points, as the last instruction that has set one of
    /// them has left it.
    pub cosine: i32,
    /// The three points that instructions refer to.
    pub reference: [usize; 3],
    /// For each of the three pointers to a zone, whether it is the letter; otherwise it is the font's own points.
    pub letter: [bool; 3],
    /// How often the next instruction that can be repeated is done.
    pub repeat: usize,
    /// The least distance that a stroke keeps.
    pub least: i32,
    /// How far a distance of the letter may be from the one in the font's list and still be replaced by it.
    pub cut_in: i32,
    /// One width for all strokes that are this near to it.
    pub single: i32,
    pub single_cut_in: i32,
    /// The size of letters, in pixels, at which the exceptions for single sizes begin, and how fine their steps are.
    pub delta_base: i32,
    pub delta_shift: i32,
    /// A distance from the list takes the sign that it has in the letter.
    pub flip: bool,
    pub rounding: Rounding,
    /// Letters are not to be changed at this size.
    pub off: bool,
    /// Letters begin with the settings of the format, not with those that the font's program for this size has left.
    pub plain: bool,
}

impl State {
    pub const FIRST: State = State {
        projection: [UNIT, 0],
        dual: [UNIT, 0],
        freedom: [UNIT, 0],
        cosine: UNIT,
        reference: [0; 3],
        letter: [true; 3],
        repeat: 1,
        least: PIXEL,
        // 17/16 of a pixel
        cut_in: 68,
        single: 0,
        single_cut_in: 0,
        delta_base: 9,
        delta_shift: 3,
        flip: true,
        rounding: Rounding::TO_GRID,
        off: false,
        plain: false,
    };

    /// The settings with which the program of a letter begins, after the font's program for this size.
    pub fn for_a_letter(self) -> State {
        let kept = if self.plain { State::FIRST } else { self };
        let State { projection, dual, freedom, cosine, reference, letter, repeat, .. } = State::FIRST;
        State { projection, dual, freedom, cosine, reference, letter, repeat, ..kept }
    }
}
