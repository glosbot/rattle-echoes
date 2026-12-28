// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Letters and accents that a text writes as one character or as several: takes the way that the font has.

use super::unicode::{combining, is_mark, parts, together};

/// A character with its number in the text.
pub(super) type Known = (char, usize);

/// Characters as a font can show them. `has` says whether it has a letter for one, and `places` whether it says itself
/// where accents go.
pub(super) fn settled(text: &[Known], has: impl Fn(char) -> bool, places: bool) -> Vec<Known> {
    let mut apart = Vec::with_capacity(text.len());
    for (i, &(character, from)) in text.iter().enumerate() {
        // Before another accent also what the font has as one letter, so that all of them come into order.
        let more = text.get(i + 1).is_some_and(|&(next, _)| combining(next) != 0);
        match character {
            // The vowel AM of Thai and of Lao is a ring above the letter, below its tone marks, and a letter.
            '\u{0E33}' | '\u{0EB3}' => {
                let (ring, letter) =
                    if character == '\u{0E33}' { ('\u{0E4D}', '\u{0E32}') } else { ('\u{0ECD}', '\u{0EB2}') };
                let mut at = apart.len();
                while at > 0 && above(apart[at - 1]) {
                    at -= 1;
                }
                let first = apart.get(at).map_or(from, |&(_, first)| first);
                apart.insert(at, (ring, first));
                apart.push((letter, from));
            }
            _ => take_apart(character, from, &has, more, &mut apart),
        }
    }
    // Marks behind one letter stand in the order of their classes.
    let mut at = 0;
    while at < apart.len() {
        let end = at + apart[at..].iter().take_while(|&&(character, _)| combining(character) != 0).count();
        apart[at..end].sort_by_key(|&(character, _)| combining(character));
        at = end + 1;
    }
    let mut out: Vec<Known> = Vec::with_capacity(apart.len());
    let mut base: Option<usize> = None;
    let mut last = 0;
    for (character, from) in apart {
        let class = combining(character);
        if let Some(base) = base {
            let beside = base + 1 == out.len();
            let free = beside || last < class && class != 0;
            let hangul = matches!(character, '\u{1161}'..='\u{11FF}');
            if free && (is_mark(character) || hangul) {
                let one = together(out[base].0, character, !places).filter(|&one| has(one));
                if let Some(one) = one {
                    out[base].0 = one;
                    continue;
                }
            }
        }
        if class == 0 {
            base = Some(out.len());
        }
        last = class;
        out.push((character, from));
    }
    out
}

/// Marks above a letter of Thai or Lao, behind which the ring goes down.
fn above((character, _): Known) -> bool {
    matches!(character, '\u{0E31}' | '\u{0E34}'..='\u{0E37}' | '\u{0E47}'..='\u{0E4E}' | '\u{0EB1}' | '\u{0EB4}'..='\u{0EB7}'
        | '\u{0EBB}' | '\u{0EC8}'..='\u{0ECE}')
}

fn take_apart(character: char, from: usize, has: &impl Fn(char) -> bool, more: bool, out: &mut Vec<Known>) {
    if more || !has(character) {
        if let Some((first, second)) = parts(character)
            && second.is_none_or(has)
        {
            let before = out.len();
            take_apart(first, from, has, more, out);
            if out[before..].iter().all(|&(part, _)| has(part)) {
                out.extend(second.map(|second| (second, from)));
                return;
            }
            out.truncate(before);
        }
        // Other widths and other ways to break a line look the same.
        let other = match character {
            '\u{00A0}' => ' ',
            '\u{2011}' => '\u{2010}',
            '\u{2010}' => '-',
            _ => character,
        };
        if other != character && !has(character) {
            return take_apart(other, from, has, more, out);
        }
    }
    out.push((character, from));
}
