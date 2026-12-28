// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a font is asked for when it sets a line itself: with pairs, ligatures, joined letters and marks.

use super::Font;
use super::bidi::mirrored;
use num::{Error, Result, Vec2};

/// Which of a font's own rules hold for a text.
#[derive(Clone, Debug, PartialEq)]
pub struct Shaping {
    /// Pairs such as A and V stand closer.
    pub kerning: bool,
    /// Letters such as f and i become one, where the font does so in every text. Joined scripts keep what they need.
    pub ligatures: bool,
    /// More of the font's features by their names of four letters, such as `smcp` for small capitals, each with 1 to turn
    /// it on, 0 to turn it off, or the number of the form that is wanted. The later one counts.
    pub features: Vec<(String, u32)>,
    /// The language, by its name in fonts, such as `TRK `, for fonts that draw a letter in another way there.
    pub language: Option<String>,
}

impl Default for Shaping {
    fn default() -> Shaping {
        Shaping { kerning: true, ligatures: true, features: Vec::new(), language: None }
    }
}

/// A stretch of a line that runs one way.
#[derive(Clone, Copy, Debug)]
pub struct Run<'a> {
    /// The whole text around it, because letters join over the ends of a stretch.
    pub text: &'a [char],
    /// The first character of the stretch in `text`.
    pub from: usize,
    /// The one after its last.
    pub to: usize,
    /// Whether it is read from right to left.
    pub right_to_left: bool,
    /// Whether the letters stand below each other.
    pub down: bool,
    /// Which rules of the font hold.
    pub shaping: &'a Shaping,
}

/// A letter that a font has set. Lengths are in the font's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    /// Its number in the font.
    pub glyph: u16,
    /// How far the next letter stands from this one: to the right, or below it where letters stand below each other.
    pub advance: f64,
    /// How far this one stands beside its own place, y upwards.
    pub shift: Vec2,
    /// The number of the first character in the text that it shows.
    pub from: usize,
    /// It sits on the letter before or behind it, as an accent does, and goes where that one goes.
    pub sits: bool,
}

/// Sets a stretch letter by letter, with the font's pairs: for a font without rules of its own.
pub(super) fn plain(font: &(impl Font + ?Sized), run: &Run) -> Result<Vec<Set>> {
    if run.down {
        return Err(Error::refused("the font doesn't say how letters stand below each other"));
    }
    let mut out: Vec<Set> = Vec::new();
    let mut places: Vec<usize> = (run.from..run.to).collect();
    if run.right_to_left {
        places.reverse();
    }
    for from in places {
        let character = run.text[from];
        let shown = if run.right_to_left { mirrored(character).unwrap_or(character) } else { character };
        let glyph =
            font.glyph(shown).ok_or_else(|| Error::refused(format!("the font has no letter for {character:?}")))?;
        if let (true, Some(last)) = (run.shaping.kerning, out.last_mut()) {
            last.advance += font.kerning(last.glyph, glyph);
        }
        out.push(Set { glyph, advance: font.advance(glyph)?, shift: Vec2::ZERO, from, sits: false });
    }
    Ok(out)
}
