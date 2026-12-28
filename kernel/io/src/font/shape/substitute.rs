// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Table 'GSUB': letters that take the place of others.

use super::context::{Call, Rules, following};
use super::layout::{Layout, Lookup, covered};
use super::line::{LIGATURE, Line, MARK};
use crate::font::Result;
use crate::font::bytes::Bytes;

/// The kind of rules that change the last letter first.
const BACKWARDS: u16 = 8;

/// The rules of table 'GSUB'.
pub(super) struct Substitute<'a>(pub Layout<'a>);

impl<'a> Substitute<'a> {
    /// Tries rules at each letter of the line.
    pub fn run(&self, line: &mut Line, number: usize, call: Call) -> Result<()> {
        let lookup = self.0.lookup(number, Self::FAR)?;
        let wanted = |line: &Line, at: usize| -> Result<bool> {
            Ok(line.slots[at].wants & call.wants != 0 && !line.passes(at, &lookup)?)
        };
        if lookup.kind == BACKWARDS {
            for at in (0..line.slots.len()).rev() {
                if wanted(line, at)? {
                    self.apply(line, at, &lookup, &call)?;
                }
            }
            return Ok(());
        }
        let mut at = 0;
        while at < line.slots.len() {
            let done = if wanted(line, at)? { self.apply(line, at, &lookup, &call)? } else { None };
            at = done.unwrap_or(at + 1);
        }
        Ok(())
    }
}

impl<'a> Rules<'a> for Substitute<'a> {
    const FAR: u16 = 7;

    fn layout(&self) -> &Layout<'a> {
        &self.0
    }

    fn part(&self, line: &mut Line, at: usize, lookup: &Lookup, part: Bytes<'a>, call: &Call) -> Result<Option<usize>> {
        let glyph = line.slots[at].glyph;
        let Some(place) = covered(part.from(usize::from(part.u16(2)?))?, glyph)? else { return Ok(None) };
        match (lookup.kind, part.u16(0)?) {
            (1, 1) => line.show(at, glyph.wrapping_add(part.u16(4)?))?,
            (1, 2) if place < usize::from(part.u16(4)?) => line.show(at, part.u16(6 + 2 * place)?)?,
            (2..=4, 1) if place < usize::from(part.u16(4)?) => {
                let set = part.from(usize::from(part.u16(6 + 2 * place)?))?;
                match lookup.kind {
                    2 => return split(line, at, set).map(Some),
                    3 => {
                        let choice = call.choice as usize;
                        if choice == 0 || choice > usize::from(set.u16(0)?) {
                            return Ok(None);
                        }
                        line.show(at, set.u16(2 * choice)?)?;
                    }
                    _ => return ligature(line, at, lookup, set, call),
                }
            }
            (1, 2) | (2..=4, 1) => return Ok(None),
            (BACKWARDS, 1) => {
                if call.depth > 0 {
                    return Ok(None);
                }
                return backwards(line, at, lookup, part, place);
            }
            _ => return Err(part.wrong("has a rule of an unknown kind")),
        }
        Ok(Some(at + 1))
    }
}

/// One letter becomes several, or none.
fn split(line: &mut Line, at: usize, set: Bytes<'_>) -> Result<usize> {
    let count = usize::from(set.u16(0)?);
    if count == 0 {
        line.slots.remove(at);
        return Ok(at);
    }
    if count == 1 {
        line.show(at, set.u16(2)?)?;
        return Ok(at + 1);
    }
    let mut one = line.slots[at].clone();
    if one.family == 0 {
        one.family = line.family();
        one.part = 0;
        one.split = true;
    }
    line.slots.splice(at..=at, vec![one.clone(); count]);
    for i in 0..count {
        line.show(at + i, set.u16(2 + 2 * i)?)?;
        if one.split {
            line.slots[at + i].part = i.min(255) as u8;
        }
        if line.kinds.classes.is_none() && one.class == LIGATURE {
            line.slots[at + i].class = 1;
        }
    }
    Ok(at + count)
}

/// Several letters become one.
fn ligature(line: &mut Line, at: usize, lookup: &Lookup, set: Bytes<'_>, call: &Call) -> Result<Option<usize>> {
    for i in 0..usize::from(set.u16(0)?) {
        let one = set.from(usize::from(set.u16(2 + 2 * i)?))?;
        line.step(one)?;
        let count = usize::from(one.u16(2)?);
        if count == 0 {
            continue;
        }
        let fits = |slot: &super::line::Slot, i: usize| Ok(slot.glyph == one.u16(4 + 2 * i)?);
        if let Some(found) = following(line, at, lookup, call, count - 1, fits)? {
            return join(line, &found, one.u16(0)?).map(Some);
        }
    }
    Ok(None)
}

/// Puts a ligature in the place of these letters. Marks that stand between them, or follow the last one, keep the part on
/// which they sit.
fn join(line: &mut Line, found: &[usize], glyph: u16) -> Result<usize> {
    let at = found[0];
    let marks = found[1..].iter().all(|&i| line.slots[i].class == MARK);
    // A letter that takes up its own marks stays what it was, and so does a mark of several marks.
    let same = marks && found.len() > 1 || found.len() == 1;
    let parts = |line: &Line, i: usize| line.slots[i].parts.max(1);
    let family = if same { 0 } else { line.family() };
    let from = found.iter().map(|&i| line.slots[i].from).min().unwrap_or(0);
    if !same {
        let mut before = 0u8;
        for (k, &here) in found.iter().enumerate() {
            let (own, last) = (parts(line, here), line.slots[here].ligature());
            let after = found.get(k + 1).copied().unwrap_or(line.slots.len());
            for i in here + 1..after {
                let slot = &mut line.slots[i];
                if slot.class != MARK
                    || k + 1 == found.len() && (last == 0 || slot.ligature() != last || slot.part == 0)
                {
                    if k + 1 == found.len() {
                        break;
                    }
                    continue;
                }
                let part = if last != 0 && slot.ligature() == last && slot.part > 0 { slot.part.min(own) } else { own };
                (slot.family, slot.part, slot.split) = (family, before.saturating_add(part), false);
            }
            before = before.saturating_add(own);
        }
        let slot = &mut line.slots[at];
        (slot.family, slot.part, slot.parts, slot.split) = (family, 0, before, false);
    }
    line.slots[at].from = from;
    line.show(at, glyph)?;
    if line.kinds.classes.is_none() && !same {
        line.slots[at].class = LIGATURE;
    }
    for &gone in found[1..].iter().rev() {
        line.slots.remove(gone);
    }
    // On from the letter behind the last one that was joined; the marks in between are left.
    Ok(found[found.len() - 1] + 2 - found.len())
}

/// The kind that begins at the end: one letter for another, by what stands around it.
fn backwards(line: &mut Line, at: usize, lookup: &Lookup, part: Bytes<'_>, place: usize) -> Result<Option<usize>> {
    let side = |line: &Line, start: usize, step: isize| -> Result<(bool, usize)> {
        let (count, mut here) = (usize::from(part.u16(start)?), at);
        let end = start + 2 + 2 * count;
        for i in 0..count {
            let list = part.from(usize::from(part.u16(start + 2 + 2 * i)?))?;
            match line.next(here, step, lookup, false, |slot| Ok(covered(list, slot.glyph)?.is_some()))? {
                Some(next) => here = next,
                None => return Ok((false, end)),
            }
        }
        Ok((true, end))
    };
    let (before, end) = side(line, 4, -1)?;
    let (after, end) = side(line, end, 1)?;
    if !(before && after) || place >= usize::from(part.u16(end)?) {
        return Ok(None);
    }
    line.show(at, part.u16(end + 2 + 2 * place)?)?;
    Ok(Some(at + 1))
}
