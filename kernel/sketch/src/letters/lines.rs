// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a text is broken that is wider than its box.

use super::place::unknown;
use super::style::Words;
use num::Result;
use std::ops::Range;

/// The lines of a paragraph, at least one, as stretches of its characters. One that is wider than the room takes as many
/// words as fit, and the next one begins with the word after them, without the spaces in between. `ends` tells after how
/// many characters of a word a letter ends.
pub(super) fn broken(
    text: &[char],
    room: f64,
    words: Words,
    width: impl Fn(Range<usize>) -> Result<f64>,
    ends: impl Fn(Range<usize>) -> Result<Vec<usize>>,
) -> Result<Vec<Range<usize>>> {
    let mut out = Vec::new();
    let mut from = 0;
    while text[from..].iter().any(|&c| c != ' ') && width(from..text.len())? > room {
        let end = match fitting(text, from, room, &width)? {
            Some(end) => end,
            None => {
                let start = from + text[from..].iter().take_while(|&&c| c == ' ').count();
                let end = start + text[start..].iter().take_while(|&&c| c != ' ').count();
                match words {
                    Words::Refuse => {
                        let word: String = text[start..end].iter().collect();
                        return Err(unknown(format!(
                            "the word {word:?} is wider than its box, and where Fusion breaks it"
                        )));
                    }
                    Words::RunOut => end,
                    Words::Break => {
                        let ends = ends(start..end)?;
                        // At least one letter, however narrow the box is.
                        let mut last = ends.first().copied().unwrap_or(end);
                        for &next in ends.iter().skip(1) {
                            if width(from..next)? > room {
                                break;
                            }
                            last = next;
                        }
                        last
                    }
                }
            }
        };
        out.push(from..end);
        from = end + text[end..].iter().take_while(|&&c| c == ' ').count();
    }
    // Spaces that hang over at the end of a line make no line of their own.
    if from < text.len() || text.is_empty() {
        out.push(from..text.len());
    }
    Ok(out)
}

/// Where the last word ends that still fits on a line which is too wide as a whole.
fn fitting(
    text: &[char],
    from: usize,
    room: f64,
    width: impl Fn(Range<usize>) -> Result<f64>,
) -> Result<Option<usize>> {
    let mut last = None;
    for end in from + 1..text.len() {
        if text[end] == ' ' && text[end - 1] != ' ' {
            if width(from..end)? > room {
                break;
            }
            last = Some(end);
        }
    }
    Ok(last)
}
