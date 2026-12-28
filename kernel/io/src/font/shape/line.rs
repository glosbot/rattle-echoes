// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The letters of a line while the rules of a font change them, and which of them a rule sees.

use super::layout::{Lookup, class, covered};
use super::unicode::is_mark;
use crate::font::Result;
use crate::font::bytes::Bytes;
use num::Vec2;

// Classes of letters in table 'GDEF'.
pub(super) const LIGATURE: u8 = 2;
pub(super) const MARK: u8 = 3;

const RIGHT_TO_LEFT: u16 = 1;
const NO_BASES: u16 = 2;
const NO_LIGATURES: u16 = 4;
pub(super) const NO_MARKS: u16 = 8;

/// So many times a line may ask for a rule, so that a damaged font can't keep us busy for ever.
const MOST_STEPS: usize = 4_000_000;
/// So long a line of so many characters may get.
const LONGEST: usize = 64;

/// One letter of a line.
#[derive(Clone, Debug)]
pub(super) struct Slot {
    pub glyph: u16,
    pub character: char,
    /// The number of the first character that it shows.
    pub from: usize,
    /// Bits of the features that hold for it.
    pub wants: u32,
    /// Base, ligature, mark or a part of a letter; 0 when the font doesn't say.
    pub class: u8,
    /// The class of a mark for rules that see only some of them.
    pub kind: u16,
    /// A joiner or the like that no rule has made visible.
    pub unseen: bool,
    /// Letters that came out of one ligature, or one split, have this number in common; 0 for all others.
    pub family: u32,
    /// Of a mark: on which part of the ligature it sits, from 1. Of a letter that was split: which part it is, from 0.
    pub part: u8,
    /// Of a ligature: from how many parts it was made.
    pub parts: u8,
    /// It is one of several into which a letter was split.
    pub split: bool,

    pub advance: f64,
    pub shift: Vec2,
    /// The letter on which it sits, by its place in the line.
    pub on: Option<usize>,
    /// How much higher than the letter before it stands, when a rule hangs it there. The flag says that the last letter of
    /// such a chain stands on the baseline, and not the first.
    pub hung: Option<(usize, f64, bool)>,
}

impl Slot {
    /// The number of the ligature that it is, or on which it sits; 0 for none.
    pub fn ligature(&self) -> u32 {
        if self.split { 0 } else { self.family }
    }
}

/// What table 'GDEF' says of the letters.
#[derive(Clone, Copy)]
pub(super) struct Kinds<'a> {
    pub classes: Option<Bytes<'a>>,
    marks: Option<Bytes<'a>>,
    sets: Option<Bytes<'a>>,
}

impl<'a> Kinds<'a> {
    pub fn read(gdef: Option<Bytes<'a>>) -> Result<Kinds<'a>> {
        let Some(gdef) = gdef else { return Ok(Kinds { classes: None, marks: None, sets: None }) };
        let part = |at: usize| match gdef.u16(at)? {
            0 => Ok(None),
            offset => gdef.from(usize::from(offset)).map(Some),
        };
        let sets = if gdef.u16(2)? >= 2 { part(12)? } else { None };
        Ok(Kinds { classes: part(4)?, marks: part(10)?, sets })
    }

    fn holds(&self, set: usize, glyph: u16) -> Result<bool> {
        let Some(sets) = self.sets else { return Ok(false) };
        if set >= usize::from(sets.u16(2)?) {
            return Ok(false);
        }
        Ok(covered(sets.from(sets.u32(4 + 4 * set)? as usize)?, glyph)?.is_some())
    }
}

/// The letters of a line in the order in which they are read.
pub(super) struct Line<'a> {
    pub slots: Vec<Slot>,
    pub kinds: Kinds<'a>,
    families: u32,
    steps: usize,
    longest: usize,
}

impl<'a> Line<'a> {
    pub fn new(slots: Vec<Slot>, kinds: Kinds<'a>) -> Result<Line<'a>> {
        let longest = (slots.len() + 16) * LONGEST;
        let mut line = Line { slots, kinds, families: 0, steps: 0, longest };
        for i in 0..line.slots.len() {
            let mark = is_mark(line.slots[i].character) && !line.slots[i].unseen;
            line.show(i, line.slots[i].glyph)?;
            if kinds.classes.is_none() {
                line.slots[i].class = if mark { MARK } else { 1 };
            }
            line.slots[i].unseen = super::unicode::is_unseen(line.slots[i].character);
        }
        Ok(line)
    }

    /// Puts another letter into a place.
    pub fn show(&mut self, at: usize, glyph: u16) -> Result<()> {
        let slot = &mut self.slots[at];
        slot.glyph = glyph;
        slot.unseen = false;
        if let Some(classes) = self.kinds.classes {
            slot.class = class(classes, glyph)?.min(255) as u8;
        }
        slot.kind = match self.kinds.marks {
            Some(marks) if slot.class == MARK => class(marks, glyph)?,
            _ => 0,
        };
        Ok(())
    }

    pub fn family(&mut self) -> u32 {
        self.families += 1;
        self.families
    }

    /// Counts the work, and says when a font never ends.
    pub fn step(&mut self, table: Bytes<'_>) -> Result<()> {
        self.steps += 1;
        if self.steps > MOST_STEPS || self.slots.len() > self.longest {
            return Err(table.wrong("has rules that never end"));
        }
        Ok(())
    }

    /// Whether these rules pass over a letter.
    pub fn passes(&self, at: usize, lookup: &Lookup) -> Result<bool> {
        let slot = &self.slots[at];
        let flags = lookup.flags;
        Ok(match slot.class {
            1 => flags & NO_BASES != 0,
            LIGATURE => flags & NO_LIGATURES != 0,
            MARK if flags & NO_MARKS != 0 => true,
            MARK => match (lookup.marks, flags >> 8) {
                (Some(set), _) => !self.kinds.holds(set, slot.glyph)?,
                (None, 0) => false,
                (None, kind) => slot.kind != kind,
            },
            _ => false,
        })
    }

    /// The next place from which `fits` holds, going by `step`; `None` when a letter that counts stands in between.
    /// Joiners are passed over when they don't fit: `apart` says that one that keeps letters apart isn't.
    pub fn next(
        &self,
        mut at: usize,
        step: isize,
        lookup: &Lookup,
        apart: bool,
        fits: impl Fn(&Slot) -> Result<bool>,
    ) -> Result<Option<usize>> {
        loop {
            let Some(next) = at.checked_add_signed(step).filter(|&next| next < self.slots.len()) else {
                return Ok(None);
            };
            at = next;
            if self.passes(at, lookup)? {
                continue;
            }
            let slot = &self.slots[at];
            if fits(slot)? {
                return Ok(Some(at));
            }
            if !slot.unseen || apart && slot.character == '\u{200C}' {
                return Ok(None);
            }
        }
    }
}

impl Lookup {
    /// Whether the last letter of a chain that hangs together stands on the baseline.
    pub fn last_on_line(&self) -> bool {
        self.flags & RIGHT_TO_LEFT != 0
    }
}
