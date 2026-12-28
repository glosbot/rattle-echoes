// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The dictionaries and number forms of tables 'CFF ' and 'CFF2'.

use super::Result;
use super::bytes::Bytes;
use super::store::Store;

/// Numbers by the operator that follows them. An operator of two bytes counts as 12 × 256 + the second.
pub(super) struct Dictionary(Vec<(u16, Vec<f64>)>);

impl Dictionary {
    /// `store` is given for 'CFF2', where a number can have variations: only its usual value is kept here.
    pub fn read(data: Bytes<'_>, store: Option<Store<'_>>) -> Result<Dictionary> {
        let mut entries = Vec::new();
        let mut numbers = Vec::new();
        let mut index = 0u16;
        let mut at = 0;
        while at < data.len() {
            let b = data.u8(at)?;
            at += 1;
            match b {
                12 => {
                    entries.push((12 << 8 | u16::from(data.u8(at)?), std::mem::take(&mut numbers)));
                    at += 1;
                }
                22 if store.is_some() => {
                    let number: f64 = numbers.pop().ok_or(data.wrong("has a number missing"))?;
                    index = number as u16;
                    entries.push((22, vec![number]));
                    numbers.clear();
                }
                23 if store.is_some() => {
                    let Some(store) = store else { continue };
                    let count = numbers.pop().ok_or(data.wrong("has a number missing"))? as usize;
                    let regions = store.scalars(index, &[])?.len();
                    let all = count.checked_mul(regions + 1).filter(|&all| all <= numbers.len());
                    let all = all.ok_or(data.wrong("has a number missing"))?;
                    numbers.truncate(numbers.len() - all + count);
                }
                0..=21 | 24 => entries.push((u16::from(b), std::mem::take(&mut numbers))),
                28 => {
                    numbers.push(f64::from(data.i16(at)?));
                    at += 2;
                }
                29 => {
                    numbers.push(f64::from(data.u32(at)? as i32));
                    at += 4;
                }
                30 => numbers.push(decimal(data, &mut at)?),
                32..=254 => numbers.push(small(data, b, &mut at)?),
                _ => return Err(data.wrong("has an unknown entry")),
            }
            if numbers.len() > 513 {
                return Err(data.wrong("has an entry with too many numbers"));
            }
        }
        Ok(Dictionary(entries))
    }

    pub fn get(&self, operator: u16) -> Option<&[f64]> {
        for (name, numbers) in &self.0 {
            if *name == operator {
                return Some(numbers);
            }
        }
        None
    }

    /// An entry that says where something begins.
    pub fn place(&self, cff: Bytes<'_>, operator: u16) -> Result<Option<usize>> {
        match self.get(operator) {
            None => Ok(None),
            Some([at]) if *at >= 0.0 && *at <= cff.len() as f64 => Ok(Some(*at as usize)),
            Some(_) => Err(cff.wrong("has a wrong place")),
        }
    }
}

/// A whole number of one or two bytes, of which `first` is read already.
pub(super) fn small(data: Bytes<'_>, first: u8, at: &mut usize) -> Result<f64> {
    let first = i32::from(first);
    if first < 247 {
        return Ok(f64::from(first - 139));
    }
    let second = i32::from(data.u8(*at)?);
    *at += 1;
    Ok(f64::from(if first < 251 { (first - 247) * 256 + second + 108 } else { (251 - first) * 256 - second - 108 }))
}

/// A decimal number, one sign in each half byte.
fn decimal(data: Bytes<'_>, at: &mut usize) -> Result<f64> {
    let mut text = String::new();
    loop {
        let byte = data.u8(*at)?;
        *at += 1;
        for half in [byte >> 4, byte & 15] {
            match half {
                0..=9 => text.push(char::from(b'0' + half)),
                10 => text.push('.'),
                11 => text.push('E'),
                12 => text.push_str("E-"),
                14 => text.push('-'),
                15 => {
                    return text.parse::<f64>().map_err(|_| data.wrong("has a number that isn't one"));
                }
                _ => return Err(data.wrong("has a number that isn't one")),
            }
        }
        if text.len() > 64 {
            return Err(data.wrong("has a number that isn't one"));
        }
    }
}
