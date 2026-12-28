// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Table 'kern': the spacing of pairs, in Microsoft's form (version 0) and in Apple's (version 1). Only parts for lines of
//! text from left to right count. Apple's contextual parts (format 1) are not pairs: `contextual` says that there are some.

use super::bytes::Bytes;
use super::{Result, error};

/// The pairs of a font.
#[derive(Clone, Debug, Default)]
pub(crate) struct Kerning {
    pairs: Vec<((u16, u16), i32)>,
    classes: Vec<Classes>,
    /// It also has rules for whole words, which are not read.
    pub contextual: bool,
}

/// A part that spaces classes of letters: the value of a pair is `values[left + right]` of their entries.
#[derive(Clone, Debug)]
struct Classes {
    left_first: u16,
    left: Vec<u32>,
    right_first: u16,
    right: Vec<u32>,
    values: Vec<i16>,
}

impl Kerning {
    pub fn read(kern: Bytes<'_>) -> Result<Kerning> {
        let mut out = Kerning::default();
        match kern.u16(0)? {
            0 => out.microsoft(kern)?,
            1 if kern.u16(2)? == 0 => out.apple(kern)?,
            _ => return error("the font's table 'kern' has a version that this program doesn't read"),
        }
        out.pairs.sort_by_key(|&(pair, _)| pair);
        let mut sums: Vec<((u16, u16), i32)> = Vec::new();
        for (pair, value) in out.pairs {
            match sums.last_mut() {
                Some(last) if last.0 == pair => last.1 = last.1.saturating_add(value),
                _ => sums.push((pair, value)),
            }
        }
        out.pairs = sums;
        Ok(out)
    }

    pub fn of(&self, left: u16, right: u16) -> f64 {
        let mut sum = match self.pairs.binary_search_by_key(&(left, right), |&(pair, _)| pair) {
            Ok(i) => f64::from(self.pairs[i].1),
            Err(_) => 0.0,
        };
        for part in &self.classes {
            let entry = |glyph: u16, first: u16, list: &[u32]| {
                glyph.checked_sub(first).and_then(|i| list.get(usize::from(i))).copied()
            };
            let (Some(a), Some(b)) =
                (entry(left, part.left_first, &part.left), entry(right, part.right_first, &part.right))
            else {
                continue;
            };
            sum += f64::from(part.values.get(a as usize + b as usize).copied().unwrap_or(0));
        }
        sum
    }

    fn microsoft(&mut self, kern: Bytes<'_>) -> Result<()> {
        let mut at = 4;
        for _ in 0..kern.u16(2)? {
            let (length, kind) = (usize::from(kern.u16(at + 2)?), kern.u16(at + 4)?);
            // The high byte is the format. Of the low bits, 1 is for level text, 2 for least distances, 4 for a shift
            // upwards.
            let format = kind >> 8;
            if kind & 7 != 1 || !(format == 0 || format == 2) {
                at += length.max(6);
                continue;
            }
            if format == 2 {
                self.by_classes(kern.from(at)?, 6)?;
                at += length.max(14);
                continue;
            }
            let count = self.listed(kern.from(at + 6)?)?;
            // The length has 16 bits and is wrong for a long list.
            at += 14 + 6 * count;
        }
        Ok(())
    }

    fn apple(&mut self, kern: Bytes<'_>) -> Result<()> {
        let mut at = 8;
        for _ in 0..kern.u32(4)? {
            let (length, coverage) = (kern.u32(at)? as usize, kern.u16(at + 4)?);
            if length < 8 {
                return Err(kern.wrong("has a part that is too short"));
            }
            // Upright text, shifts across the line and variations don't count.
            if coverage & 0xE000 == 0 {
                match coverage & 0xFF {
                    0 => _ = self.listed(kern.from(at + 8)?)?,
                    2 => self.by_classes(kern.from(at)?, 8)?,
                    1 => self.contextual = true,
                    3 => self.small_classes(kern.from(at + 8)?)?,
                    _ => {}
                }
            }
            at = at.checked_add(length).ok_or(kern.wrong("ends too early"))?;
        }
        Ok(())
    }

    /// Format 0: a list of pairs, its head at the start of `part`. Gives their number.
    fn listed(&mut self, part: Bytes<'_>) -> Result<usize> {
        let count = usize::from(part.u16(0)?);
        for i in 0..count {
            let entry = part.part(8 + 6 * i, 6)?;
            self.pairs.push(((entry.u16(0)?, entry.u16(2)?), i32::from(entry.i16(4)?)));
        }
        Ok(count)
    }

    /// Format 2: `part` begins with the head of the subtable, `head` bytes long. All places count from there.
    fn by_classes(&mut self, part: Bytes<'_>, head: usize) -> Result<()> {
        let array = usize::from(part.u16(head + 6)?);
        let classes = |at: usize, less: usize| -> Result<(u16, Vec<u32>)> {
            let (first, count) = (part.u16(at)?, usize::from(part.u16(at + 2)?));
            let mut out = Vec::with_capacity(count);
            for i in 0..count {
                let value = usize::from(part.u16(at + 4 + 2 * i)?);
                // A place in bytes; on the left it includes where the values begin.
                let Some(value) = value.checked_sub(less) else {
                    return Err(part.wrong("has a class outside its values"));
                };
                out.push((value / 2) as u32);
            }
            Ok((first, out))
        };
        let (left_first, left) = classes(usize::from(part.u16(head + 2)?), array)?;
        let (right_first, right) = classes(usize::from(part.u16(head + 4)?), 0)?;
        let most = |list: &[u32]| list.iter().copied().max().unwrap_or(0) as usize;
        let count = most(&left) + most(&right) + 1;
        let mut values = Vec::new();
        for i in 0..count {
            values.push(part.i16(array + 2 * i)?);
        }
        self.classes.push(Classes { left_first, left, right_first, right, values });
        Ok(())
    }

    /// Format 3: classes of one byte and an index into a short list of values.
    fn small_classes(&mut self, part: Bytes<'_>) -> Result<()> {
        let glyphs = usize::from(part.u16(0)?);
        let (values, lefts, rights) = (usize::from(part.u8(2)?), usize::from(part.u8(3)?), usize::from(part.u8(4)?));
        let left_at = 6 + 2 * values;
        let (right_at, index_at) = (left_at + glyphs, left_at + 2 * glyphs);
        let class = |at: usize, count: usize, step: usize| -> Result<Vec<u32>> {
            let mut out = Vec::with_capacity(glyphs);
            for i in 0..glyphs {
                let class = usize::from(part.u8(at + i)?);
                if class >= count {
                    return Err(part.wrong("has a class that does not exist"));
                }
                out.push((class * step) as u32);
            }
            Ok(out)
        };
        let (left, right) = (class(left_at, lefts, rights)?, class(right_at, rights, 1)?);
        let mut list = Vec::with_capacity(lefts * rights);
        for i in 0..lefts * rights {
            let index = usize::from(part.u8(index_at + i)?);
            if index >= values {
                return Err(part.wrong("names a value that does not exist"));
            }
            list.push(part.i16(6 + 2 * index)?);
        }
        self.classes.push(Classes { left_first: 0, left, right_first: 0, right, values: list });
        Ok(())
    }
}
