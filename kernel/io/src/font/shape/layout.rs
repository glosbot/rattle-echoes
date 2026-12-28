// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tables 'GSUB' and 'GPOS' have in common: scripts, features, and lists of letters.

use crate::font::Result;
use crate::font::bytes::Bytes;

/// A table of rules, 'GSUB' or 'GPOS'.
#[derive(Clone, Copy)]
pub(super) struct Layout<'a> {
    table: Bytes<'a>,
    features: usize,
    lookups: usize,
    /// Which list of features holds for the script and the language, `None` when the font names neither.
    system: Option<usize>,
    /// The features that take the place of others where the font varies.
    replaced: Option<Bytes<'a>>,
}

/// A list of rules of one kind.
#[derive(Clone, Debug)]
pub(super) struct Lookup {
    pub kind: u16,
    pub flags: u16,
    /// The number of a list of marks: all others are passed over.
    pub marks: Option<usize>,
    /// Where each part begins in the table.
    pub parts: Vec<usize>,
}

impl<'a> Layout<'a> {
    /// `scripts` are the names under which the script may be there, the best one first.
    pub fn new(table: Bytes<'a>, scripts: &[&str], language: Option<&str>, place: &[f64]) -> Result<Layout<'a>> {
        if table.u16(0)? != 1 {
            return Err(table.wrong("has a version that this program doesn't read"));
        }
        let offset = |at: usize| table.u16(at).map(usize::from);
        let list = offset(4)?;
        let mut system = None;
        if list != 0 {
            for name in scripts {
                if let Some(script) = tagged(table, list, name)? {
                    let mut own = None;
                    if let Some(language) = language {
                        own = tagged(table.from(script)?, 2, language)?.map(|at| script + at);
                    }
                    system = match (own, offset(script)?) {
                        (Some(own), _) => Some(own),
                        (None, 0) => None,
                        (None, usual) => Some(script + usual),
                    };
                    break;
                }
            }
        }
        let replaced = if table.u16(2)? >= 1 && table.u32(10)? != 0 {
            replaced(table.from(table.u32(10)? as usize)?, place)?
        } else {
            None
        };
        Ok(Layout { table, features: offset(6)?, lookups: offset(8)?, system, replaced })
    }

    /// The numbers of the rules behind a feature, `None` when the script doesn't have it.
    pub fn feature(&self, name: &str) -> Result<Option<Vec<usize>>> {
        let Some(system) = self.system else { return Ok(None) };
        for i in 0..usize::from(self.table.u16(system + 4)?) {
            let number = usize::from(self.table.u16(system + 6 + 2 * i)?);
            let entry = self.table.part(self.features + 2 + 6 * number, 6)?;
            if entry.part(0, 4)?.all() == name.as_bytes() {
                return Ok(Some(self.rules(number, usize::from(entry.u16(4)?))?));
            }
        }
        Ok(None)
    }

    /// The rules that always hold for the script.
    pub fn required(&self) -> Result<Vec<usize>> {
        let Some(system) = self.system else { return Ok(Vec::new()) };
        match usize::from(self.table.u16(system + 2)?) {
            0xFFFF => Ok(Vec::new()),
            // Some fonts without any feature say number 0 here.
            number if number >= usize::from(self.table.u16(self.features)?) => Ok(Vec::new()),
            number => {
                let offset = self.table.u16(self.features + 2 + 6 * number + 4)?;
                self.rules(number, usize::from(offset))
            }
        }
    }

    fn rules(&self, number: usize, offset: usize) -> Result<Vec<usize>> {
        let mut feature = self.table.from(self.features + offset)?;
        if let Some(replaced) = self.replaced {
            for i in 0..usize::from(replaced.u16(4)?) {
                if usize::from(replaced.u16(6 + 6 * i)?) == number {
                    feature = replaced.from(replaced.u32(8 + 6 * i)? as usize)?;
                }
            }
        }
        (0..usize::from(feature.u16(2)?)).map(|i| feature.u16(4 + 2 * i).map(usize::from)).collect()
    }

    /// `far` is the kind of rule that only says where the real one lies.
    pub fn lookup(&self, number: usize, far: u16) -> Result<Lookup> {
        let table = self.table;
        if self.lookups == 0 || number >= usize::from(table.u16(self.lookups)?) {
            return Err(table.wrong("names rules that it doesn't have"));
        }
        let start = self.lookups + usize::from(table.u16(self.lookups + 2 + 2 * number)?);
        let (mut kind, flags, count) = (table.u16(start)?, table.u16(start + 2)?, usize::from(table.u16(start + 4)?));
        let mut parts = Vec::with_capacity(count);
        let extended = kind == far;
        for i in 0..count {
            let mut part = start + usize::from(table.u16(start + 6 + 2 * i)?);
            if extended {
                kind = table.u16(part + 2)?;
                part += table.u32(part + 4)? as usize;
            }
            parts.push(part);
        }
        let marks = if flags & 0x10 != 0 { Some(usize::from(table.u16(start + 6 + 2 * count)?)) } else { None };
        Ok(Lookup { kind, flags, marks, parts })
    }

    pub fn from(&self, at: usize) -> Result<Bytes<'a>> {
        self.table.from(at)
    }
}

/// Where the entry with this name begins, in a list of names with places.
fn tagged(table: Bytes<'_>, list: usize, name: &str) -> Result<Option<usize>> {
    for i in 0..usize::from(table.u16(list)?) {
        let entry = table.part(list + 2 + 6 * i, 6)?;
        if entry.part(0, 4)?.all() == name.as_bytes() {
            // The places of scripts count from their list, those of languages from their script, where the list begins at 2.
            let from = if list == 2 { 0 } else { list };
            return Ok(Some(from + usize::from(entry.u16(4)?)));
        }
    }
    Ok(None)
}

/// The first set of other features whose conditions hold at this place of a variable font.
fn replaced<'a>(variations: Bytes<'a>, place: &[f64]) -> Result<Option<Bytes<'a>>> {
    for i in 0..variations.u32(4)? as usize {
        let (conditions, features) = (variations.u32(8 + 8 * i)? as usize, variations.u32(12 + 8 * i)? as usize);
        let mut all = true;
        if conditions != 0 {
            let set = variations.from(conditions)?;
            for k in 0..usize::from(set.u16(0)?) {
                let condition = set.from(set.u32(2 + 4 * k)? as usize)?;
                let part = |at: usize| condition.i16(at).map(|v| f64::from(v) / 16384.0);
                let value = place.get(usize::from(condition.u16(2)?)).copied().unwrap_or(0.0);
                all &= condition.u16(0)? == 1 && part(4)? <= value && value <= part(6)?;
            }
        }
        if all {
            return Ok(if features == 0 { None } else { Some(variations.from(features)?) });
        }
    }
    Ok(None)
}

/// The place of a letter in a list of letters, `None` when it isn't there.
pub(super) fn covered(list: Bytes<'_>, glyph: u16) -> Result<Option<usize>> {
    let count = usize::from(list.u16(2)?);
    match list.u16(0)? {
        1 => {
            let at = first(count, |i| Ok(list.u16(4 + 2 * i)? >= glyph))?;
            Ok(if at < count && list.u16(4 + 2 * at)? == glyph { Some(at) } else { None })
        }
        2 => {
            let at = first(count, |i| Ok(list.u16(6 + 6 * i)? >= glyph))?;
            if at == count || list.u16(4 + 6 * at)? > glyph {
                return Ok(None);
            }
            Ok(Some(usize::from(list.u16(8 + 6 * at)?) + usize::from(glyph - list.u16(4 + 6 * at)?)))
        }
        _ => Err(list.wrong("has a list of letters of an unknown kind")),
    }
}

/// The class of a letter, 0 for those that are not named.
pub(super) fn class(list: Bytes<'_>, glyph: u16) -> Result<u16> {
    match list.u16(0)? {
        1 => {
            let begin = list.u16(2)?;
            match glyph.checked_sub(begin) {
                Some(i) if i < list.u16(4)? => list.u16(6 + 2 * usize::from(i)),
                _ => Ok(0),
            }
        }
        2 => {
            let count = usize::from(list.u16(2)?);
            let at = first(count, |i| Ok(list.u16(6 + 6 * i)? >= glyph))?;
            if at == count || list.u16(4 + 6 * at)? > glyph { Ok(0) } else { list.u16(8 + 6 * at) }
        }
        _ => Err(list.wrong("has a list of classes of an unknown kind")),
    }
}

/// The first number below `count` for which it holds; from there on it holds for all.
fn first(count: usize, holds: impl Fn(usize) -> Result<bool>) -> Result<usize> {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = (low + high) / 2;
        if holds(middle)? { high = middle } else { low = middle + 1 }
    }
    Ok(low)
}
