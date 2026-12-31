// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Words that have to fit into a space: they are made smaller, or refused. Nothing runs over a border.

use crate::ink::{Anchor, Ink};
use num::{Error, Result, Vec2};

/// The heights of letters of ISO 3098 that words may be made smaller to, in millimetres.
const HEIGHTS: [f64; 6] = [10.0, 7.0, 5.0, 3.5, 2.5, 1.8];
/// The smallest height that a value of a title block or a table is written with, in millimetres.
pub const SMALLEST: f64 = 2.5;

/// The width of one line of words, in millimetres. An argument for a character that the letters have not.
pub fn width(text: &str, height: f64) -> Result<f64> {
    crate::font::width(text, height)
}

/// The largest height, not above `height` and not below `smallest`, at which the words are at most `room` wide. The
/// heights of ISO 3098 are tried one after another. Refused, with the name of the field, when even the smallest does not
/// fit.
pub fn fitting(field: &str, text: &str, height: f64, smallest: f64, room: f64) -> Result<f64> {
    let tries = std::iter::once(height).chain(HEIGHTS.into_iter().filter(|h| *h < height));
    for tried in tries.take_while(|h| *h >= smallest - 1e-9) {
        if width(text, tried)? <= room + 1e-9 {
            return Ok(tried);
        }
    }
    Err(Error::refused(format!(
        "{field}: \"{text}\" is wider than {} mm even with letters of {smallest} mm",
        crate::sheet::number(room)
    )))
}

/// Writes words that fit into `room`, see [`fitting`]. Returns the height that was used.
pub fn write(ink: &mut Ink, field: &str, at: Vec2, anchor: Anchor, text: &str, height: f64, room: f64) -> Result<f64> {
    let used = fitting(field, text, height, SMALLEST.min(height), room)?;
    ink.write(at, used, anchor, text);
    Ok(used)
}

/// Breaks words into lines at most `room` wide at the given height. A line break in the text stays one. Refused when a
/// single word is wider than the room.
pub fn wrap(field: &str, text: &str, height: f64, room: f64) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if width(&longer, height)? <= room + 1e-9 {
                line = longer;
                continue;
            }
            if width(word, height)? > room + 1e-9 {
                return Err(Error::refused(format!("{field}: the word \"{word}\" is wider than the space")));
            }
            lines.push(std::mem::replace(&mut line, word.to_string()));
        }
        lines.push(line);
    }
    Ok(lines)
}
