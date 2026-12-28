// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Table 'GPOS': letters that stand elsewhere than their widths say.

use super::context::{Call, Rules};
use super::layout::{Layout, Lookup, class, covered};
use super::line::{Line, MARK, NO_MARKS, Slot};
use crate::font::Result;
use crate::font::bytes::Bytes;
use num::Vec2;

/// What a number gets at a place of a variable font, by the two numbers of its entry.
pub(super) type Vary<'a> = &'a dyn Fn(u16, u16) -> Result<f64>;

/// The rules of table 'GPOS'.
pub(super) struct Position<'a> {
    pub layout: Layout<'a>,
    pub vary: Vary<'a>,
    /// The line runs from right to left.
    pub right_to_left: bool,
    /// The letters stand below each other, so it is their heights that count.
    pub down: bool,
}

impl<'a> Position<'a> {
    /// Tries rules at each letter of the line.
    pub fn run(&self, line: &mut Line, number: usize, call: Call) -> Result<()> {
        let lookup = self.layout.lookup(number, Self::FAR)?;
        let mut at = 0;
        while at < line.slots.len() {
            let wanted = line.slots[at].wants & call.wants != 0 && !line.passes(at, &lookup)?;
            let done = if wanted { self.apply(line, at, &lookup, &call)? } else { None };
            at = done.unwrap_or(at + 1);
        }
        Ok(())
    }

    /// Four numbers of a record of which `format` says which are there: right, up, and the two widths.
    fn add(&self, slot: &mut Slot, part: Bytes<'_>, record: Bytes<'_>, format: u16) -> Result<()> {
        let mut at = 0;
        let mut values = [0.0; 4];
        for (i, value) in values.iter_mut().enumerate() {
            if format & 1 << i != 0 {
                *value = f64::from(record.i16(at)?);
                at += 2;
            }
        }
        for (i, value) in values.iter_mut().enumerate() {
            if format & 0x10 << i != 0 {
                *value += self.device(part, usize::from(record.u16(at)?))?;
                at += 2;
            }
        }
        slot.shift = slot.shift + Vec2::new(values[0], values[1]);
        slot.advance += values[if self.down { 3 } else { 2 }];
        Ok(())
    }

    /// What a table of corrections adds. Those for single sizes in pixels say nothing about the exact letters.
    fn device(&self, part: Bytes<'_>, offset: usize) -> Result<f64> {
        if offset == 0 {
            return Ok(0.0);
        }
        let device = part.from(offset)?;
        if device.u16(4)? == 0x8000 { (self.vary)(device.u16(0)?, device.u16(2)?) } else { Ok(0.0) }
    }

    /// A point at which letters are joined, `None` for an offset of 0.
    fn anchor(&self, table: Bytes<'_>, offset: u16) -> Result<Option<Vec2>> {
        if offset == 0 {
            return Ok(None);
        }
        let anchor = table.from(usize::from(offset))?;
        let mut place = Vec2::new(f64::from(anchor.i16(2)?), f64::from(anchor.i16(4)?));
        if anchor.u16(0)? == 3 {
            let more = |at: usize| self.device(anchor, usize::from(anchor.u16(at)?));
            place = place + Vec2::new(more(6)?, more(8)?);
        }
        Ok(Some(place))
    }

    fn pair(
        &self,
        line: &mut Line,
        at: usize,
        lookup: &Lookup,
        part: Bytes<'_>,
        place: usize,
    ) -> Result<Option<usize>> {
        let Some(next) = line.next(at, 1, lookup, false, |slot| Ok(!slot.unseen))? else { return Ok(None) };
        let (first, second) = (line.slots[at].glyph, line.slots[next].glyph);
        let formats = [part.u16(4)?, part.u16(6)?];
        let [one, two] = formats.map(|format| 2 * format.count_ones() as usize);
        let (record, from) = match part.u16(0)? {
            1 => {
                if place >= usize::from(part.u16(8)?) {
                    return Ok(None);
                }
                let set = part.from(usize::from(part.u16(10 + 2 * place)?))?;
                let size = 2 + one + two;
                let mut found = None;
                for i in 0..usize::from(set.u16(0)?) {
                    if set.u16(2 + i * size)? == second {
                        found = Some(set.part(4 + i * size, one + two)?);
                        break;
                    }
                }
                (found, set)
            }
            2 => {
                let classes = |at: usize| part.from(usize::from(part.u16(at)?));
                let (a, b) = (class(classes(8)?, first)?, class(classes(10)?, second)?);
                let (firsts, seconds) = (part.u16(12)?, part.u16(14)?);
                if a >= firsts || b >= seconds {
                    return Ok(None);
                }
                let i = usize::from(a) * usize::from(seconds) + usize::from(b);
                (Some(part.part(16 + i * (one + two), one + two)?), part)
            }
            _ => return Err(part.wrong("has pairs of an unknown kind")),
        };
        let Some(record) = record else { return Ok(None) };
        self.add(&mut line.slots[at], from, record.part(0, one)?, formats[0])?;
        self.add(&mut line.slots[next], from, record.part(one, two)?, formats[1])?;
        Ok(Some(if formats[1] == 0 { next } else { next + 1 }))
    }

    /// Hangs a letter on the one before it, where the end of that one and its own beginning meet.
    fn hang(
        &self,
        line: &mut Line,
        at: usize,
        lookup: &Lookup,
        part: Bytes<'_>,
        place: usize,
    ) -> Result<Option<usize>> {
        let count = usize::from(part.u16(4)?);
        if place >= count {
            return Ok(None);
        }
        let Some(entry) = self.anchor(part, part.u16(6 + 4 * place)?)? else { return Ok(None) };
        let list = part.from(usize::from(part.u16(2)?))?;
        let Some(before) = line.next(at, -1, lookup, false, |slot| Ok(!slot.unseen))? else { return Ok(None) };
        let exit = match covered(list, line.slots[before].glyph)? {
            Some(i) if i < count => self.anchor(part, part.u16(8 + 4 * i)?)?,
            _ => None,
        };
        let Some(exit) = exit else { return Ok(None) };
        if self.right_to_left {
            let slot = &mut line.slots[before];
            let by = exit.x + slot.shift.x;
            slot.advance -= by;
            slot.shift.x -= by;
            let slot = &mut line.slots[at];
            slot.advance = entry.x + slot.shift.x;
        } else {
            let slot = &mut line.slots[before];
            slot.advance = exit.x + slot.shift.x;
            let slot = &mut line.slots[at];
            let by = entry.x + slot.shift.x;
            slot.advance -= by;
            slot.shift.x -= by;
        }
        line.slots[at].hung = Some((before, exit.y - entry.y, lookup.last_on_line()));
        Ok(Some(at + 1))
    }

    /// Puts a mark onto a letter, a part of a ligature, or another mark.
    fn mark(
        &self,
        line: &mut Line,
        at: usize,
        lookup: &Lookup,
        part: Bytes<'_>,
        place: usize,
    ) -> Result<Option<usize>> {
        let (list, classes) = (part.from(usize::from(part.u16(4)?))?, usize::from(part.u16(6)?));
        let marks = part.from(usize::from(part.u16(8)?))?;
        let base = if lookup.kind == 6 { under_mark(line, at, lookup)? } else { under(line, at, lookup.kind == 4)? };
        let Some(base) = base else { return Ok(None) };
        let Some(row) = covered(list, line.slots[base].glyph)? else { return Ok(None) };
        if place >= usize::from(marks.u16(0)?) {
            return Ok(None);
        }
        let class = usize::from(marks.u16(2 + 4 * place)?);
        let Some(own) = self.anchor(marks, marks.u16(4 + 4 * place)?)? else { return Ok(None) };
        let mut table = part.from(usize::from(part.u16(10)?))?;
        let mut row = row;
        if lookup.kind == 5 {
            if row >= usize::from(table.u16(0)?) {
                return Ok(None);
            }
            table = table.from(usize::from(table.u16(2 + 2 * row)?))?;
            let count = usize::from(table.u16(0)?);
            if count == 0 {
                return Ok(None);
            }
            let (ligature, mark) = (&line.slots[base], &line.slots[at]);
            let known = ligature.ligature() != 0 && ligature.ligature() == mark.ligature() && mark.part > 0;
            row = if known { count.min(usize::from(mark.part)) - 1 } else { count - 1 };
        }
        if class >= classes || row >= usize::from(table.u16(0)?) {
            return Ok(None);
        }
        let Some(there) = self.anchor(table, table.u16(2 + 2 * (row * classes + class))?)? else { return Ok(None) };
        let slot = &mut line.slots[at];
        slot.shift = there - own;
        slot.on = Some(base);
        Ok(Some(at + 1))
    }
}

/// The letter that a mark stands on: the nearest one before it that is no mark. Of a letter that was split it is the
/// first part, when `first` says so.
fn under(line: &Line, at: usize, first: bool) -> Result<Option<usize>> {
    let marks = Lookup { kind: 0, flags: NO_MARKS, marks: None, parts: Vec::new() };
    let mut here = at;
    while let Some(base) = line.next(here, -1, &marks, false, |slot| Ok(!slot.unseen))? {
        let slot = &line.slots[base];
        let inside = |before: &Slot| {
            before.class != MARK && before.split && before.family == slot.family && before.part + 1 == slot.part
        };
        if !(first && slot.split && slot.part > 0 && base > 0 && inside(&line.slots[base - 1])) {
            return Ok(Some(base));
        }
        here = base;
    }
    Ok(None)
}

/// The mark on which another mark stands: the one before it, when both sit on the same part of a ligature.
fn under_mark(line: &Line, at: usize, lookup: &Lookup) -> Result<Option<usize>> {
    let all = Lookup { flags: lookup.flags & !0xE, ..lookup.clone() };
    let Some(base) = line.next(at, -1, &all, false, |slot| Ok(!slot.unseen))? else { return Ok(None) };
    let (one, two) = (&line.slots[base], &line.slots[at]);
    let same = if one.ligature() == two.ligature() {
        one.ligature() == 0 || one.part == two.part
    } else {
        // One of them is itself a ligature of marks.
        one.ligature() > 0 && one.part == 0 || two.ligature() > 0 && two.part == 0
    };
    Ok(if one.class == MARK && same { Some(base) } else { None })
}

impl<'a> Rules<'a> for Position<'a> {
    const FAR: u16 = 9;

    fn layout(&self) -> &Layout<'a> {
        &self.layout
    }

    fn part(&self, line: &mut Line, at: usize, lookup: &Lookup, part: Bytes<'a>, _: &Call) -> Result<Option<usize>> {
        let Some(place) = covered(part.from(usize::from(part.u16(2)?))?, line.slots[at].glyph)? else {
            return Ok(None);
        };
        match (lookup.kind, part.u16(0)?) {
            (1, kind @ (1 | 2)) => {
                let format = part.u16(4)?;
                let size = 2 * format.count_ones() as usize;
                let start = if kind == 1 { 6 } else { 8 + place * size };
                if kind == 2 && place >= usize::from(part.u16(6)?) {
                    return Ok(None);
                }
                self.add(&mut line.slots[at], part, part.part(start, size)?, format)?;
                Ok(Some(at + 1))
            }
            (2, _) => self.pair(line, at, lookup, part, place),
            (3, 1) => self.hang(line, at, lookup, part, place),
            (4..=6, 1) => self.mark(line, at, lookup, part, place),
            _ => Err(part.wrong("has a rule of an unknown kind")),
        }
    }
}

/// Gives every letter its place: marks move with what they stand on, and chains of letters that hang on each other begin
/// on the baseline. Afterwards `shift` counts from the pen, which goes on by `advance`.
pub(super) fn settle(line: &mut Line, right_to_left: bool) {
    let count = line.slots.len();
    // The height of each letter in its chain, from the first one, and which chain that is.
    let (mut heights, mut chains) = (vec![0.0; count], (0..count).collect::<Vec<_>>());
    let mut ends: Vec<Option<(usize, bool)>> = vec![None; count];
    for at in 0..count {
        if let Some((before, up, last)) = line.slots[at].hung {
            (heights[at], chains[at]) = (heights[before] + up, chains[before]);
            ends[chains[at]] = Some((at, last));
        }
    }
    for at in 0..count {
        if let Some((end, last)) = ends[chains[at]] {
            line.slots[at].shift.y += heights[at] - if last { heights[end] } else { 0.0 };
        }
    }
    for at in 0..count {
        if let Some(base) = line.slots[at].on {
            let between = |from: usize, to: usize| line.slots[from..to].iter().map(|slot| slot.advance).sum::<f64>();
            let pen = if right_to_left { between(base + 1, at + 1) } else { -between(base, at) };
            line.slots[at].shift = line.slots[at].shift + line.slots[base].shift + Vec2::new(pen, 0.0);
        }
    }
}
