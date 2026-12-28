// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The order in which the letters of a paragraph stand when some of it runs from right to left: the Unicode
//! Bidirectional Algorithm, UAX #9 of Unicode 15.1 (https://www.unicode.org/reports/tr9/). The names of the rules
//! (P2, X9, W1, N0, L1 and so on) are those of that report.
//!
//! [`levels`] gives each character its embedding level (rules P2 to I2), [`of_line`] adjusts them for one line (L1),
//! [`order`] or [`runs`] tell where they stand (L2), and [`mirrored`] gives the other shape of a bracket or sign that
//! is drawn right to left (L4). Splitting a text into paragraphs (P1) and into lines is left to the caller, and so is
//! moving combining marks (L3), which belongs to drawing.

mod brackets;
mod classes;
mod explicit;
mod line;
mod resolve;
mod tables;

use classes::class_of;
pub use line::{of_line, order, runs};

/// Which way a paragraph runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    /// From left to right: paragraph level 0.
    LeftToRight,
    /// From right to left: paragraph level 1.
    RightToLeft,
    /// As its first strong letter says (P2, P3), left to right when there is none.
    Auto,
}

/// What [`levels`] finds out about a paragraph. An even level runs left to right, an odd one right to left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Levels {
    /// The level of the paragraph: 0 or 1.
    pub base: u8,
    /// One level for each character. Those that are [`removed`] have the level of the one before them, or `base`.
    pub levels: Vec<u8>,
}

/// The embedding levels of one paragraph, before the adjustment for its lines. A paragraph separator inside it ends
/// all embeddings and isolates; the caller usually splits there. Takes time in proportion to the length, but for
/// sorting the bracket pairs.
pub fn levels(paragraph: &[char], base: Base) -> Levels {
    explicit::levels(paragraph, base)
}

/// The character that looks like the mirror image of this one, if it has one: what to draw instead at an odd level
/// (L4). Some characters that are mirrored in print, such as the integral sign, have no such partner.
pub fn mirrored(character: char) -> Option<char> {
    let code = u32::from(character);
    let at = tables::MIRRORS.binary_search_by_key(&code, |&entry| entry >> 16).ok()?;
    char::from_u32(tables::MIRRORS[at] & 0xFFFF)
}

/// Whether a character belongs to a script whose letters join each other: Arabic, Syriac and their kin, N'Ko, Mongolian,
/// Mandaic, Phags-pa, Manichaean, Psalter Pahlavi, Hanifi Rohingya, Sogdian and Adlam.
pub fn joins(character: char) -> bool {
    matches!(u32::from(character),
        0x620..=0x64A | 0x66E..=0x6D3 | 0x6D5 | 0x6FA..=0x6FF | 0x710..=0x72F | 0x74D..=0x77F | 0x7CA..=0x7EA
        | 0x840..=0x858 | 0x860..=0x86A | 0x870..=0x887 | 0x889..=0x88E | 0x8A0..=0x8C9 | 0x1820..=0x18AA | 0xA840..=0xA871
        | 0xFB50..=0xFDFF | 0xFE70..=0xFEFC | 0x10AC0..=0x10AE4 | 0x10B80..=0x10BAF | 0x10D00..=0x10D23
        | 0x10F30..=0x10F59 | 0x1E900..=0x1E943)
}

/// Whether rule X9 leaves a character out: the codes for embeddings and overrides and their end, and all of class BN.
/// The latter are invisible controls, among them the zero width joiner and non-joiner, which a caller that joins
/// letters has to look at before it drops them. Such a character shows nothing.
pub fn removed(character: char) -> bool {
    class_of(character).removed_by_x9()
}
