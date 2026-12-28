// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The item variation store of the OpenType format: numbers that change with the place of a variable font. 'HVAR', 'VVAR',
//! 'MVAR' and 'CFF2' keep theirs in it, and so do 'GDEF' and 'GPOS'.

use super::Result;
use super::bytes::Bytes;

/// How much a region of the places counts at `place`: 1 at its peak, 0 outside, linear between. Each axis has a start, a
/// peak and an end, and the factors multiply. An axis whose three numbers are out of order, or reach over 0 to a peak
/// elsewhere, does not count, as the format says.
pub(crate) fn scalar(region: &[[f64; 3]], place: &[f64]) -> f64 {
    let mut all = 1.0;
    for (&[start, peak, end], &at) in region.iter().zip(place) {
        if start > peak || peak > end || (start < 0.0 && end > 0.0) || peak == 0.0 || at == peak {
            continue;
        }
        if at <= start || at >= end {
            return 0.0;
        }
        all *= if at < peak { (at - start) / (peak - start) } else { (end - at) / (end - peak) };
    }
    all
}

/// A number of 16 bits with 14 after the point.
pub(crate) fn fixed14(data: Bytes<'_>, at: usize) -> Result<f64> {
    Ok(f64::from(data.i16(at)?) / 16384.0)
}

/// An item variation store, read where it lies. A number in it is named by two indices, `outer` and `inner`.
#[derive(Clone, Copy)]
pub(crate) struct Store<'a> {
    data: Bytes<'a>,
    regions: Bytes<'a>,
    axes: usize,
    parts: usize,
}

/// One part of a store: which regions its rows of numbers belong to.
struct Part<'a> {
    data: Bytes<'a>,
    rows: usize,
    words: usize,
    long: bool,
    regions: usize,
}

impl<'a> Store<'a> {
    /// `data` begins where the store begins.
    pub fn read(data: Bytes<'a>) -> Result<Store<'a>> {
        if data.u16(0)? != 1 {
            return Err(data.wrong("has a store of variations in an unknown format"));
        }
        let regions = data.from(data.u32(2)? as usize)?;
        let axes = usize::from(regions.u16(0)?);
        Ok(Store { data, regions, axes, parts: usize::from(data.u16(6)?) })
    }

    fn part(&self, outer: u16) -> Result<Part<'a>> {
        if usize::from(outer) >= self.parts {
            return Err(self.data.wrong("asks for a part of its variations that it does not have"));
        }
        let data = self.data.from(self.data.u32(8 + 4 * usize::from(outer))? as usize)?;
        let words = data.u16(2)?;
        let part = Part {
            data,
            rows: usize::from(data.u16(0)?),
            words: usize::from(words & 0x7FFF),
            long: words & 0x8000 != 0,
            regions: usize::from(data.u16(4)?),
        };
        if part.words > part.regions {
            return Err(data.wrong("has variations with more wide numbers than numbers"));
        }
        Ok(part)
    }

    /// How much each of a part's regions counts at `place`, which has one number for each axis.
    pub fn scalars(&self, outer: u16, place: &[f64]) -> Result<Vec<f64>> {
        // A font without axes has no place: then nothing counts.
        if !place.is_empty() && place.len() != self.axes {
            return Err(self.data.wrong("has variations for another number of axes"));
        }
        let part = self.part(outer)?;
        let mut out = Vec::with_capacity(part.regions);
        let count = usize::from(self.regions.u16(2)?);
        // Without a place no region counts, and none has to be read: a damaged file can name very many.
        if place.is_empty() {
            return Ok(vec![0.0; part.regions]);
        }
        let mut region = vec![[0.0; 3]; self.axes];
        for i in 0..part.regions {
            let which = usize::from(part.data.u16(6 + 2 * i)?);
            if which >= count {
                return Err(self.data.wrong("names a region of places that it does not have"));
            }
            let at = 4 + 6 * self.axes * which;
            for (axis, numbers) in region.iter_mut().enumerate() {
                for (k, number) in numbers.iter_mut().enumerate() {
                    *number = fixed14(self.regions, at + 6 * axis + 2 * k)?;
                }
            }
            out.push(scalar(&region, place));
        }
        Ok(out)
    }

    /// How much the number with these indices has changed at `place`, not rounded. 0xFFFF in both stands for a number that
    /// never changes; so does an empty `place`, that of a font without axes.
    pub fn delta(&self, outer: u16, inner: u16, place: &[f64]) -> Result<f64> {
        if (outer, inner) == (0xFFFF, 0xFFFF) || place.is_empty() {
            return Ok(0.0);
        }
        let scalars = self.scalars(outer, place)?;
        let part = self.part(outer)?;
        if usize::from(inner) >= part.rows {
            return Err(self.data.wrong("asks for a variation that it does not have"));
        }
        let (wide, narrow) = if part.long { (4, 2) } else { (2, 1) };
        let size = part.words * wide + (part.regions - part.words) * narrow;
        let mut at = 6 + 2 * part.regions + usize::from(inner) * size;
        let mut sum = 0.0;
        for (i, scalar) in scalars.iter().enumerate() {
            let width = if i < part.words { wide } else { narrow };
            let value = match width {
                4 => f64::from(part.data.u32(at)? as i32),
                2 => f64::from(part.data.i16(at)?),
                _ => f64::from(part.data.u8(at)? as i8),
            };
            sum += value * scalar;
            at += width;
        }
        Ok(sum)
    }
}

/// The delta that belongs to item `item` of a mapped table, by the map at `offset` of `table` (0: the item is the inner
/// index of part 0).
pub(crate) fn mapped(table: Bytes<'_>, offset: usize, item: usize) -> Result<(u16, u16)> {
    if offset == 0 {
        return match u16::try_from(item) {
            Ok(inner) => Ok((0, inner)),
            Err(_) => Err(table.wrong("has no variation for this letter")),
        };
    }
    let map = table.from(offset)?;
    let (form, format) = (map.u8(0)?, map.u8(1)?);
    let (count, start) = match form {
        0 => (usize::from(map.u16(2)?), 4),
        1 => (map.u32(2)? as usize, 6),
        _ => return Err(table.wrong("has a map of variations in an unknown format")),
    };
    if count == 0 {
        return Err(table.wrong("has an empty map of variations"));
    }
    let size = usize::from((format & 0x30) >> 4) + 1;
    let bits = usize::from(format & 0x0F) + 1;
    // Items after the last one of the map have the last one's entry.
    let entry = map.uint(start + size * item.min(count - 1), size)?;
    Ok(((entry >> bits) as u16, (entry & ((1 << bits) - 1)) as u16))
}
