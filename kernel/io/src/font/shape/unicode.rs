// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Asks the tables of Unicode.

use super::tables::{COMBINING, EASY, FORMS, JOINING, KINDS, PAIRS, SCRIPTS, TAGS};

/// Scripts that are no script of their own.
pub(super) const COMMON: u8 = 0;
const INHERITED: u8 = 1;

/// How a letter joins its neighbours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Joining {
    No,
    /// To the letter before it only.
    Right,
    Left,
    Both,
    /// It has no forms, but its neighbours join it.
    Causing,
    /// A mark: the letters around it join each other.
    Passed,
    /// Two letters of Syriac that have rules of their own; both join to the letter before them.
    Alaph,
    Dalath,
}

fn of(table: &[u32], character: char) -> u8 {
    let code = u32::from(character);
    match table.partition_point(|&entry| entry >> 8 <= code) {
        0 => 0,
        after => (table[after - 1] & 0xFF) as u8,
    }
}

/// The number of a character's script, [`COMMON`] for one that goes with any.
pub(super) fn script(character: char) -> u8 {
    match of(&SCRIPTS, character) {
        INHERITED => COMMON,
        script => script,
    }
}

/// The name of a script in fonts, and whether its letters stay in their order.
pub(super) fn tag(script: u8) -> (&'static str, bool) {
    match usize::from(script).checked_sub(2) {
        Some(at) => (TAGS[at], at < EASY),
        None => ("DFLT", true),
    }
}

pub(super) fn joining(character: char) -> Joining {
    match of(&JOINING, character) {
        1 => Joining::Right,
        2 => Joining::Left,
        3 => Joining::Both,
        4 => Joining::Causing,
        5 => Joining::Passed,
        6 => Joining::Alaph,
        7 => Joining::Dalath,
        _ => Joining::No,
    }
}

/// The class by which marks after one letter are put in order. Those of Hebrew and Arabic have other numbers than in
/// Unicode, so that a dot or a doubling sign comes to its letter before the vowels do, as fonts expect it.
pub(super) fn combining(character: char) -> u8 {
    const HEBREW: [u8; 17] = [22, 15, 16, 17, 23, 18, 19, 20, 21, 14, 24, 12, 25, 13, 10, 11, 26];
    match of(&COMBINING, character) {
        class @ 10..=26 => HEBREW[usize::from(class - 10)],
        class @ 27..=32 => class + 1,
        33 => 27,
        class => class,
    }
}

pub(super) fn is_mark(character: char) -> bool {
    of(&KINDS, character) & 1 != 0
}

/// Characters that show nothing themselves, such as joiners.
pub(super) fn is_unseen(character: char) -> bool {
    of(&KINDS, character) & 2 != 0
}

const SYLLABLES: u32 = 0xAC00;
const FIRSTS: u32 = 0x1100;
const VOWELS: u32 = 0x1161;
const LASTS: u32 = 0x11A7;

/// The two parts of a letter, or its other name alone.
pub(super) fn parts(character: char) -> Option<(char, Option<char>)> {
    let code = u32::from(character);
    if (SYLLABLES..SYLLABLES + 11172).contains(&code) {
        let i = code - SYLLABLES;
        return Some(if i.is_multiple_of(28) {
            (char::from_u32(FIRSTS + i / 588)?, char::from_u32(VOWELS + i % 588 / 28))
        } else {
            (char::from_u32(code - i % 28)?, char::from_u32(LASTS + i % 28))
        });
    }
    let rows = PAIRS.as_chunks::<3>().0;
    let at = rows.binary_search_by_key(&code, |row| row[0] >> 1).ok()?;
    let [_, first, second] = rows[at];
    Some((char::from_u32(first)?, char::from_u32(second).filter(|&second| second != '\0')))
}

/// The letter that two parts make. With `any`, also one that Unicode always leaves apart.
pub(super) fn together(first: char, second: char, any: bool) -> Option<char> {
    let (a, b) = (u32::from(first), u32::from(second));
    if (FIRSTS..FIRSTS + 19).contains(&a) && (VOWELS..VOWELS + 21).contains(&b) {
        return char::from_u32(SYLLABLES + ((a - FIRSTS) * 21 + (b - VOWELS)) * 28);
    }
    if (SYLLABLES..SYLLABLES + 11172).contains(&a)
        && (a - SYLLABLES).is_multiple_of(28)
        && (LASTS + 1..LASTS + 28).contains(&b)
    {
        return char::from_u32(a + b - LASTS);
    }
    let row = PAIRS.as_chunks::<3>().0.iter().find(|row| (any || row[0] & 1 == 0) && row[1] == a && row[2] == b)?;
    char::from_u32(row[0] >> 1)
}

/// The character that shows a letter of Arabic in one of its forms: 0 alone, 1 last, 2 first, 3 in the middle.
pub(super) fn form(character: char, form: u32) -> Option<char> {
    let rows = FORMS.as_chunks::<2>().0;
    let at = rows.binary_search_by_key(&(u32::from(character) << 8 | form), |row| row[0]).ok()?;
    char::from_u32(rows[at][1])
}
