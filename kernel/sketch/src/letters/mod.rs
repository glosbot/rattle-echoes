// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Texts as Fusion draws them: which letter stands where, and the exact borders of each. README.md beside this file says
//! what is measured on Fusion's own files and what is assumed.

mod areas;
pub mod bidi;
mod bold;
mod curves;
mod line;
mod lines;
mod outline;
mod parts;
mod place;
mod shape;
mod style;
mod track;

pub use areas::{Spot, areas, areas_in};
pub use curves::Curves;
pub use outline::{Contour, Outline, Piece};
pub use parts::parts;
pub use place::{Align, Lettering, Place, Text, TextBox, TextPath, draw, draw_in, spots, spots_in};
pub use shape::{Run, Set, Shaping};
pub use style::{Fit, Flow, Level, Setting, Side, Size, Style, TextAlong, TextPoint, Words};

use num::Result;

/// What placing letters needs to know of a font. `io::font::Face` is one. Lengths are in the font's own units, y upwards.
pub trait Font {
    /// The number of the letter that shows a character, `None` when the font doesn't have it.
    fn glyph(&self, character: char) -> Option<u16>;

    /// How far the next letter stands from this one.
    fn advance(&self, glyph: u16) -> Result<f64>;

    /// What is added between two letters: mostly 0, less than 0 for a pair such as A and V.
    fn kerning(&self, left: u16, right: u16) -> f64;

    /// The outline of a letter, from its origin on the baseline.
    fn outline(&self, glyph: u16) -> Result<Outline>;

    /// How high its lines are and how wide its letters.
    fn measures(&self) -> Measures;

    /// The size of the square that the letters are drawn in, by which other programs measure a font.
    fn em(&self) -> f64 {
        1000.0
    }

    /// The letters of a stretch of a line, from left to right, or from top to bottom, with all rules that the font has for
    /// them: ligatures, joined letters, pairs and accents. Without rules of its own a font sets one letter for each
    /// character.
    fn shaped(&self, run: &Run) -> Result<Vec<Set>> {
        shape::plain(self, run)
    }

    /// Where a line under the letters runs, and one through them. `None` when the font doesn't say.
    fn bands(&self) -> [Option<Band>; 2] {
        [None; 2]
    }
}

/// A straight band along a line of text, in the font's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// How high its middle lies above the baseline; negative below it.
    pub middle: f64,
    /// How wide it is.
    pub thickness: f64,
}

/// Lengths that belong to a whole font, in its own units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    /// How far a line reaches above its baseline.
    pub ascent: f64,
    /// How far a line reaches below its baseline, a positive number.
    pub descent: f64,
    /// The gap that the font asks for between two lines. Fusion leaves it out.
    pub line_gap: f64,
    /// The average width of a letter, as the font tells it.
    pub average_width: f64,
}
