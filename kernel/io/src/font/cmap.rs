// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Table 'cmap': which letter shows which character.

use super::bytes::Bytes;
use super::{Result, error};

/// The characters of the second half of the Macintosh's own set, which old fonts list their letters by. The first half is
/// ASCII (Unicode's table MAPPINGS/VENDORS/APPLE/ROMAN.TXT).
static MACINTOSH: [u16; 128] = [
    0x00C4, 0x00C5, 0x00C7, 0x00C9, 0x00D1, 0x00D6, 0x00DC, 0x00E1, 0x00E0, 0x00E2, 0x00E4, 0x00E3, 0x00E5, 0x00E7,
    0x00E9, 0x00E8, 0x00EA, 0x00EB, 0x00ED, 0x00EC, 0x00EE, 0x00EF, 0x00F1, 0x00F3, 0x00F2, 0x00F4, 0x00F6, 0x00F5,
    0x00FA, 0x00F9, 0x00FB, 0x00FC, 0x2020, 0x00B0, 0x00A2, 0x00A3, 0x00A7, 0x2022, 0x00B6, 0x00DF, 0x00AE, 0x00A9,
    0x2122, 0x00B4, 0x00A8, 0x2260, 0x00C6, 0x00D8, 0x221E, 0x00B1, 0x2264, 0x2265, 0x00A5, 0x00B5, 0x2202, 0x2211,
    0x220F, 0x03C0, 0x222B, 0x00AA, 0x00BA, 0x03A9, 0x00E6, 0x00F8, 0x00BF, 0x00A1, 0x00AC, 0x221A, 0x0192, 0x2248,
    0x2206, 0x00AB, 0x00BB, 0x2026, 0x00A0, 0x00C0, 0x00C3, 0x00D5, 0x0152, 0x0153, 0x2013, 0x2014, 0x201C, 0x201D,
    0x2018, 0x2019, 0x00F7, 0x25CA, 0x00FF, 0x0178, 0x2044, 0x20AC, 0x2039, 0x203A, 0xFB01, 0xFB02, 0x2021, 0x00B7,
    0x201A, 0x201E, 0x2030, 0x00C2, 0x00CA, 0x00C1, 0x00CB, 0x00C8, 0x00CD, 0x00CE, 0x00CF, 0x00CC, 0x00D3, 0x00D4,
    0xF8FF, 0x00D2, 0x00DA, 0x00DB, 0x00D9, 0x0131, 0x02C6, 0x02DC, 0x00AF, 0x02D8, 0x02D9, 0x02DA, 0x00B8, 0x02DD,
    0x02DB, 0x02C7,
];

/// The letters for the characters of a font.
#[derive(Clone, Debug, Default)]
pub(crate) struct CharacterMap {
    /// The letter for each character, by character.
    characters: Vec<(u32, u16)>,
    /// A symbol font: a character below 256 also stands at 0xF000 more.
    symbol: bool,
    /// Variants (format 14) that are the usual letter: selector, first and last character.
    usual: Vec<(u32, u32, u32)>,
    /// Variants with a letter of their own: selector, character, letter.
    own: Vec<(u32, u32, u16)>,
}

impl CharacterMap {
    pub fn read(cmap: Bytes<'_>) -> Result<CharacterMap> {
        let count = usize::from(cmap.u16(2)?);
        let mut out = CharacterMap::default();
        for i in 0..count {
            let entry = 4 + 8 * i;
            if (cmap.u16(entry)?, cmap.u16(entry + 2)?) == (0, 5) {
                let part = cmap.from(cmap.u32(entry + 4)? as usize)?;
                if part.u16(0)? == 14 {
                    out.variants(part)?;
                }
            }
        }
        // The first of these that the font has: platform and encoding. Those with every character of Unicode come first,
        // then symbols and the Macintosh's set.
        for wanted in [(3, 10), (0, 6), (0, 4), (3, 1), (0, 3), (0, 2), (0, 1), (0, 0), (3, 0), (1, 0)] {
            for i in 0..count {
                let entry = 4 + 8 * i;
                if (cmap.u16(entry)?, cmap.u16(entry + 2)?) != wanted {
                    continue;
                }
                let part = cmap.from(cmap.u32(entry + 4)? as usize)?;
                out.characters = match part.u16(0)? {
                    0 => bytes(part)?,
                    2 => high_bytes(part)?,
                    4 => ranges(part)?,
                    6 => list(part)?,
                    8 => groups(part, 8204, false)?,
                    10 => trimmed(part)?,
                    12 => groups(part, 12, false)?,
                    13 => groups(part, 12, true)?,
                    format => {
                        return error(format!(
                            "the font lists its characters in format {format}, which this program doesn't read"
                        ));
                    }
                };
                out.symbol = wanted == (3, 0);
                if wanted == (1, 0) {
                    macintosh(&mut out.characters);
                }
                return Ok(out);
            }
        }
        error("the font doesn't say which letter shows which character of Unicode")
    }

    pub fn glyph(&self, character: char) -> Option<u16> {
        let code = u32::from(character);
        let find = |code: u32| {
            let i = self.characters.binary_search_by_key(&code, |&(code, _)| code).ok()?;
            Some(self.characters[i].1)
        };
        find(code).or_else(|| if self.symbol && code < 256 { find(0xF000 + code) } else { None })
    }

    /// The letter for a character followed by a variation selector, `None` when the font lists no such pair.
    pub fn variant(&self, character: char, selector: char) -> Option<u16> {
        let (code, selector) = (u32::from(character), u32::from(selector));
        if let Ok(i) = self.own.binary_search_by_key(&(selector, code), |&(s, c, _)| (s, c)) {
            return Some(self.own[i].2);
        }
        let usual = self.usual.iter().any(|&(s, first, last)| s == selector && code >= first && code <= last);
        if usual { self.glyph(character) } else { None }
    }

    /// Format 14.
    fn variants(&mut self, part: Bytes<'_>) -> Result<()> {
        let records = part.u32(6)? as usize;
        let mut before = 0;
        for i in 0..records {
            let at = 10 + 11 * i;
            let selector = part.uint(at, 3)? as u32;
            if selector < before {
                return Err(part.wrong("has variants that aren't in order"));
            }
            before = selector + 1;
            let (usual, own) = (part.u32(at + 3)? as usize, part.u32(at + 7)? as usize);
            if usual != 0 {
                for k in 0..part.u32(usual)? as usize {
                    let first = part.uint(usual + 4 + 4 * k, 3)? as u32;
                    self.usual.push((selector, first, first + u32::from(part.u8(usual + 7 + 4 * k)?)));
                    // Each range takes 4 bytes: a damaged file can't name more than it has.
                    if self.usual.len() > part.len() {
                        return Err(part.wrong("has more variants than it can hold"));
                    }
                }
            }
            if own != 0 {
                for k in 0..part.u32(own)? as usize {
                    let at = own + 4 + 5 * k;
                    self.own.push((selector, part.uint(at, 3)? as u32, part.u16(at + 3)?));
                    if self.own.len() > part.len() {
                        return Err(part.wrong("has more variants than it can hold"));
                    }
                }
            }
        }
        self.own.sort_unstable();
        Ok(())
    }
}

/// Turns codes of the Macintosh's set into those of Unicode.
fn macintosh(characters: &mut Vec<(u32, u16)>) {
    characters.retain_mut(|(code, _)| {
        if *code >= 256 {
            return false;
        }
        if *code >= 128 {
            *code = u32::from(MACINTOSH[*code as usize - 128]);
        }
        true
    });
    characters.sort_unstable();
}

/// Format 0: a letter for each of 256 codes.
fn bytes(part: Bytes<'_>) -> Result<Vec<(u32, u16)>> {
    let mut out = Vec::new();
    for code in 0..256u32 {
        let glyph = u16::from(part.u8(6 + code as usize)?);
        if glyph != 0 {
            out.push((code, glyph));
        }
    }
    Ok(out)
}

/// Format 2: codes of one or two bytes, by their first one (the sets of East Asia).
fn high_bytes(part: Bytes<'_>) -> Result<Vec<(u32, u16)>> {
    let mut out = Vec::new();
    for high in 0..256usize {
        let key = usize::from(part.u16(6 + 2 * high)?) / 8;
        let head = 518 + 8 * key;
        let (first, count) = (usize::from(part.u16(head)?), usize::from(part.u16(head + 2)?));
        let (delta, offset) = (part.u16(head + 4)?, usize::from(part.u16(head + 6)?));
        // Key 0: the byte is a code of its own.
        let lows = if key == 0 {
            if high >= first && high < first + count { high..high + 1 } else { 0..0 }
        } else {
            first..(first + count).min(256)
        };
        for low in lows {
            // The offset counts from its own place in the table.
            let glyph = match part.u16(head + 6 + offset + 2 * (low - first))? {
                0 => 0,
                glyph => glyph.wrapping_add(delta),
            };
            if glyph != 0 {
                let code = if key == 0 { low } else { high << 8 | low };
                out.push((code as u32, glyph));
            }
        }
    }
    out.sort_unstable();
    Ok(out)
}

/// Format 4: ranges of characters below 65536.
fn ranges(part: Bytes<'_>) -> Result<Vec<(u32, u16)>> {
    let segments = usize::from(part.u16(6)?) / 2;
    let (ends, starts) = (14, 16 + 2 * segments);
    let (deltas, offsets) = (starts + 2 * segments, starts + 4 * segments);
    let mut out: Vec<(u32, u16)> = Vec::new();
    let mut next = 0u32;
    for i in 0..segments {
        let (first, last) = (part.u16(starts + 2 * i)?, part.u16(ends + 2 * i)?);
        let (delta, offset) = (part.u16(deltas + 2 * i)?, usize::from(part.u16(offsets + 2 * i)?));
        if u32::from(first) < next || last < first {
            return Err(part.wrong("has ranges that aren't in order"));
        }
        next = u32::from(last) + 1;
        if first == 0xFFFF {
            break; // the mark for the end
        }
        for code in first..=last {
            let glyph = if offset == 0 {
                code.wrapping_add(delta)
            } else {
                // The offset counts from its own place in the table.
                match part.u16(offsets + 2 * i + offset + 2 * usize::from(code - first))? {
                    0 => 0,
                    glyph => glyph.wrapping_add(delta),
                }
            };
            if glyph != 0 {
                out.push((u32::from(code), glyph));
            }
        }
    }
    Ok(out)
}

/// Format 6: one unbroken range.
fn list(part: Bytes<'_>) -> Result<Vec<(u32, u16)>> {
    let first = u32::from(part.u16(6)?);
    let mut out = Vec::new();
    for i in 0..part.u16(8)? {
        let glyph = part.u16(10 + 2 * usize::from(i))?;
        if glyph != 0 {
            out.push((first + u32::from(i), glyph));
        }
    }
    Ok(out)
}

/// Format 10: one unbroken range of any characters.
fn trimmed(part: Bytes<'_>) -> Result<Vec<(u32, u16)>> {
    let (first, count) = (part.u32(12)?, part.u32(16)? as usize);
    if count > part.len() || first > 0x10FFFF || count > (0x11_0000 - first as usize) {
        return Err(part.wrong("has ranges that aren't in order"));
    }
    let mut out = Vec::new();
    for i in 0..count {
        let glyph = part.u16(20 + 2 * i)?;
        if glyph != 0 {
            out.push((first + i as u32, glyph));
        }
    }
    Ok(out)
}

/// Formats 8, 12 and 13: ranges of any characters, the number of them at `head`. In format 13 all characters of a range
/// have the same letter.
fn groups(part: Bytes<'_>, head: usize, same: bool) -> Result<Vec<(u32, u16)>> {
    let count = part.u32(head)? as usize;
    let mut out = Vec::new();
    let mut next = 0u32;
    for i in 0..count {
        let group = part.part(head + 4 + 12 * i, 12)?;
        let (first, last, glyph) = (group.u32(0)?, group.u32(4)?, group.u32(8)?);
        let highest = if same || last < first { u64::from(glyph) } else { u64::from(glyph) + u64::from(last - first) };
        if first < next || last < first || last > 0x10FFFF || highest > 0xFFFF {
            return Err(part.wrong("has ranges that aren't in order"));
        }
        next = last + 1;
        for code in first..=last {
            let glyph = if same { glyph } else { glyph + (code - first) } as u16;
            if glyph != 0 {
                out.push((code, glyph));
            }
        }
    }
    Ok(out)
}
