// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The letters of a drawing: a stroke font of our own, upright, of lines and arcs, in the spirit of ISO 3098 type B.
//!
//! A capital is 10 units high and the letters are one unit thick: a tenth of the height, as type B is. The `height` of
//! [`Words`] is that of a capital. Small letters are 7 units high and reach 3 units below the line. All digits are
//! equally wide. The centre lines of the strokes are what is given out; whoever draws them gives them the width
//! [`THICKNESS`] times the height.

mod latin;
mod letters;
mod shape;
mod symbols;

use crate::ink::{Anchor, Words};
use geom::Segment;
use num::{Error, Result, Vec2};

/// The width of the strokes of a letter, as a share of its height (ISO 3098, type B: h/10).
pub const THICKNESS: f64 = 0.1;
/// The room between two letters, as a share of the height (ISO 3098: two line widths).
pub const SPACING: f64 = 0.2;
/// How far small letters reach below the line on which they stand, as a share of the height.
pub const DESCENT: f64 = 0.3;

/// The lines and arcs of which words are drawn, in the plane z = 0 at their place. The baseline runs through `at` in
/// the direction of `angle`. An argument when the height is not above 0, a number is not finite, or the font has not one
/// of the characters.
pub fn strokes(words: &Words) -> Result<Vec<Segment>> {
    let Words { at, height, angle, anchor, text } = words;
    if !(at.x.is_finite() && at.y.is_finite() && angle.is_finite()) {
        return Err(Error::argument("words need a place and an angle that are numbers"));
    }
    let wide = width(text, *height)?;
    let shift = match anchor {
        Anchor::Left => 0.0,
        Anchor::Middle => -wide / 2.0,
        Anchor::Right => -wide,
    };
    let unit = height / 10.0;
    let (sin, cos) = angle.sin_cos();
    let way = Vec2::new(cos, sin);
    let mut found = Vec::new();
    let mut x = 0.0;
    for c in text.chars() {
        let glyph = shape::glyph(c)?;
        let origin = *at + way * (shift + x * unit);
        glyph.draw(origin, way, unit, &mut found)?;
        x += glyph.width + SPACING * 10.0;
    }
    Ok(found)
}

/// How wide a line of words is, from the left edge of its first letter to the right edge of its last one, by the centre
/// lines of the strokes. 0 for no text. An argument when the height is not above 0 or a character is not in the font.
pub fn width(text: &str, height: f64) -> Result<f64> {
    if !(height > 0.0 && height.is_finite()) {
        return Err(Error::argument("words need a height above 0"));
    }
    let mut sum = 0.0;
    for (i, c) in text.chars().enumerate() {
        sum += shape::glyph(c)?.width + if i > 0 { SPACING * 10.0 } else { 0.0 };
    }
    Ok(sum * height / 10.0)
}
