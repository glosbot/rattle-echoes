// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rules that look at the letters around: which other rules they call for, and where.

use super::layout::{Layout, Lookup, class, covered};
use super::line::{Line, Slot};
use crate::font::Result;
use crate::font::bytes::Bytes;

/// How deep rules may call for others.
const DEEPEST: usize = 32;

/// Rules that change a line: those of 'GSUB' and those of 'GPOS'.
pub(super) trait Rules<'a> {
    fn layout(&self) -> &Layout<'a>;

    /// The kind of rules that only say where the real ones lie. The two before it look at the letters around.
    const FAR: u16;

    /// Tries a part of a lookup at a place. Gives the place at which to go on, `None` when it doesn't fit.
    fn part(&self, line: &mut Line, at: usize, lookup: &Lookup, part: Bytes<'a>, call: &Call) -> Result<Option<usize>>;

    /// Tries a lookup at a place: the first part that fits counts.
    fn apply(&self, line: &mut Line, at: usize, lookup: &Lookup, call: &Call) -> Result<Option<usize>> {
        for &start in &lookup.parts {
            let part = self.layout().from(start)?;
            line.step(part)?;
            let done = match lookup.kind {
                kind if kind + 2 == Self::FAR => self.around(line, at, lookup, part, call, false)?,
                kind if kind + 1 == Self::FAR => self.around(line, at, lookup, part, call, true)?,
                _ => self.part(line, at, lookup, part, call)?,
            };
            if done.is_some() {
                return Ok(done);
            }
        }
        Ok(None)
    }

    /// A rule for a letter between others. `chained` also looks at letters before and after those that it changes.
    fn around(
        &self,
        line: &mut Line,
        at: usize,
        lookup: &Lookup,
        part: Bytes<'a>,
        call: &Call,
        chained: bool,
    ) -> Result<Option<usize>> {
        let look = Look { line, at, lookup, call, chained };
        let Some((found, records)) = look.found(part)? else { return Ok(None) };
        self.nested(line, found, records, call).map(Some)
    }

    /// Calls the other rules at the places that were found.
    fn nested(&self, line: &mut Line, mut found: Vec<usize>, records: Bytes<'a>, call: &Call) -> Result<usize> {
        let mut end = found[found.len() - 1] + 1;
        if call.depth == DEEPEST {
            return Err(records.wrong("has rules that call for each other for ever"));
        }
        let call = Call { depth: call.depth + 1, ..*call };
        for i in 0..records.len() / 4 {
            let which = usize::from(records.u16(4 * i)?);
            let Some(&at) = found.get(which) else { continue };
            let lookup = self.layout().lookup(usize::from(records.u16(4 * i + 2)?), Self::FAR)?;
            let before = line.slots.len();
            if at >= before || line.passes(at, &lookup)? {
                continue;
            }
            self.apply(line, at, &lookup, &call)?;
            let after = line.slots.len();
            if after > before {
                // New letters stand behind the one that was split, and count as found.
                let more = after - before;
                found.iter_mut().skip(which + 1).for_each(|place| *place += more);
                found.splice(which + 1..which + 1, at + 1..=at + more);
                end += more;
            } else if after < before {
                let less = before - after;
                let gone = less.min(found.len() - which - 1);
                found.drain(which + 1..which + 1 + gone);
                found.iter_mut().skip(which + 1).for_each(|place| *place = place.saturating_sub(less).max(at + 1));
                end = end.saturating_sub(less).max(at);
            }
        }
        Ok(end)
    }
}

/// How a rule was called.
#[derive(Clone, Copy, Debug)]
pub(super) struct Call {
    pub depth: usize,
    /// Which letters the feature is for, by their bits.
    pub wants: u32,
    /// Which of several forms was asked for, from 1.
    pub choice: u32,
}

impl Call {
    /// Whether a letter may be a part of what the rule changes.
    fn may(&self, slot: &Slot) -> bool {
        slot.wants & self.wants != 0
    }
}

/// How the letters of a rule are written down: as letters, as classes or as lists.
#[derive(Clone, Copy)]
enum Said<'a> {
    Letters,
    Classes(Bytes<'a>),
    Lists(Bytes<'a>),
}

impl Said<'_> {
    fn fits(&self, slot: &Slot, value: u16) -> Result<bool> {
        match self {
            Said::Letters => Ok(slot.glyph == value),
            Said::Classes(classes) => Ok(class(*classes, slot.glyph)? == value),
            Said::Lists(part) => Ok(covered(part.from(usize::from(value))?, slot.glyph)?.is_some()),
        }
    }
}

/// The places of the letters after `at` that fit these values.
pub(super) fn following(
    line: &Line,
    at: usize,
    lookup: &Lookup,
    call: &Call,
    count: usize,
    fits: impl Fn(&Slot, usize) -> Result<bool>,
) -> Result<Option<Vec<usize>>> {
    let mut found = Vec::with_capacity(count + 1);
    found.push(at);
    let mut last = at;
    for i in 0..count {
        match line.next(last, 1, lookup, true, |slot| Ok(call.may(slot) && fits(slot, i)?))? {
            Some(next) => {
                found.push(next);
                last = next;
            }
            None => return Ok(None),
        }
    }
    Ok(Some(found))
}

/// Whether the letters on one side fit a list of values.
fn beside(line: &Line, from: usize, step: isize, lookup: &Lookup, values: Bytes<'_>, said: Said<'_>) -> Result<bool> {
    let mut at = from;
    for i in 0..values.len() / 2 {
        let value = values.u16(2 * i)?;
        match line.next(at, step, lookup, false, |slot| said.fits(slot, value))? {
            Some(next) => at = next,
            None => return Ok(false),
        }
    }
    Ok(true)
}

type Found<'a> = Option<(Vec<usize>, Bytes<'a>)>;

/// A place in a line at which a rule is tried.
struct Look<'l> {
    line: &'l Line<'l>,
    at: usize,
    lookup: &'l Lookup,
    call: &'l Call,
    /// It also looks at letters before and after those that it changes.
    chained: bool,
}

impl Look<'_> {
    /// The places at which a rule fits, and the calls that it makes for them.
    fn found<'a>(&self, part: Bytes<'a>) -> Result<Found<'a>> {
        let glyph = self.line.slots[self.at].glyph;
        let format = part.u16(0)?;
        if format == 3 {
            return self.rule(part.from(2)?, [Said::Lists(part); 3], true);
        }
        if format != 1 && format != 2 {
            return Err(part.wrong("has a rule of an unknown kind"));
        }
        let Some(place) = covered(part.from(usize::from(part.u16(2)?))?, glyph)? else { return Ok(None) };
        // Before, among and after the letters that are changed.
        let mut said = [Said::Letters; 3];
        let (set, sets) = if format == 1 {
            (place, 4)
        } else {
            let classes = |at: usize| part.from(usize::from(part.u16(at)?));
            let own = classes(if self.chained { 6 } else { 4 })?;
            said[1] = Said::Classes(own);
            if self.chained {
                (said[0], said[2]) = (Said::Classes(classes(4)?), Said::Classes(classes(8)?));
            }
            (usize::from(class(own, glyph)?), if self.chained { 10 } else { 6 })
        };
        if set >= usize::from(part.u16(sets)?) {
            return Ok(None);
        }
        let offset = usize::from(part.u16(sets + 2 + 2 * set)?);
        if offset == 0 {
            return Ok(None);
        }
        let set = part.from(offset)?;
        for i in 0..usize::from(set.u16(0)?) {
            let found = self.rule(set.from(usize::from(set.u16(2 + 2 * i)?))?, said, false)?;
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// One rule. `whole` says that its letters begin with the one at the place; otherwise that one is known to fit.
    fn rule<'a>(&self, rule: Bytes<'a>, said: [Said<'a>; 3], whole: bool) -> Result<Found<'a>> {
        let &Look { line, at, lookup, call, chained } = self;
        // A list of numbers behind their count, of which `less` are not written down, and where it ends.
        let list = |start: usize, less: usize| -> Result<(Bytes<'a>, usize)> {
            let count = usize::from(rule.u16(start)?).saturating_sub(less);
            Ok((rule.part(start + 2, 2 * count)?, start + 2 + 2 * count))
        };
        let known = usize::from(!whole);
        let (before, among, after, records);
        if chained {
            let mut end;
            (before, end) = list(0, 0)?;
            (among, end) = list(end, known)?;
            (after, end) = list(end, 0)?;
            records = rule.part(end + 2, 4 * usize::from(rule.u16(end)?))?;
        } else {
            // Here the number of calls stands before the letters.
            let count = usize::from(rule.u16(0)?).saturating_sub(known);
            (before, after) = (rule.part(0, 0)?, rule.part(0, 0)?);
            among = rule.part(4, 2 * count)?;
            records = rule.part(4 + 2 * count, 4 * usize::from(rule.u16(2)?))?;
        }
        let mut count = among.len() / 2;
        if whole {
            if count == 0 || !said[1].fits(&line.slots[at], among.u16(0)?)? {
                return Ok(None);
            }
            count -= 1;
        }
        let from = usize::from(whole);
        let fits = |slot: &Slot, i: usize| said[1].fits(slot, among.u16(2 * (i + from))?);
        let Some(found) = following(line, at, lookup, call, count, fits)? else { return Ok(None) };
        let last = found[found.len() - 1];
        let all = beside(line, at, -1, lookup, before, said[0])? && beside(line, last, 1, lookup, after, said[2])?;
        Ok(if all { Some((found, records)) } else { None })
    }
}
