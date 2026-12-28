// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::bytes::Bytes;
use super::cff::Cff;
use super::cmap::CharacterMap;
use super::extras::{Extras, table_change};
use super::kern::Kerning;
use super::program::{Limits, Programs};
use super::variation::Variation;
use super::{Error, Result, error, glyf, shape, woff};
use num::Vec2;
use sketch::letters::{Band, Font, Measures, Outline, Run, Set};
use std::sync::Arc;

/// One face of a font file, such as Arial Bold. Lengths are in the font's units. A variable font is at its usual place
/// until [`Face::varied`] moves it.
#[derive(Clone, Debug)]
pub struct Face {
    data: Arc<Vec<u8>>,
    tables: Vec<Table>,
    /// How many units go on the size of the letters, mostly 1000 or 2048.
    pub units_per_em: f64,
    pub(crate) measures: Measures,
    pub(crate) usual_measures: Measures,
    pub(crate) extras: Extras,
    pub(crate) style: Style,
    glyphs: u16,
    pub(crate) long_loca: bool,
    /// How many letters have a width of their own. All after them have the last one's.
    widths: u16,
    characters: CharacterMap,
    pub(crate) kerning: Kerning,
    pub(crate) cff: Option<Cff>,
    /// What moves the points of the letters, `None` in a font with cubic curves. An error in it is one of every letter.
    pub(super) programs: Option<Result<Programs>>,
    pub(crate) variation: Variation,
    /// The place of a variable font in the axes' own numbers, and from -1 to 1. Both empty without axes.
    pub(crate) values: Vec<f64>,
    pub(crate) place: Vec<f64>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Table {
    pub tag: [u8; 4],
    pub start: usize,
    pub length: usize,
}

/// What a face is called, and whether it is bold or italic.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Style {
    /// The family by which Windows and Fusion know it (name 1).
    pub family: Option<String>,
    /// A wider family that some fonts name as well (name 16): 'Arial Narrow' is in 'Arial' there.
    pub wide_family: Option<String>,
    pub bold: bool,
    pub italic: bool,
}

impl Face {
    /// Reads the face with this number: 0, unless the file is a collection (.ttc). A WOFF file is unpacked first.
    pub fn read(data: Vec<u8>, number: usize) -> Result<Face> {
        let data = woff::unpacked(data)?;
        let file = Bytes::new(&data, "of tables");
        let start =
            *starts(file)?.get(number).ok_or(Error::refused(format!("the file has no font with number {number}")))?;
        let tables = tables(file.from(start)?)?;

        let head = table(&data, &tables, "head")?;
        let units_per_em = f64::from(head.u16(18)?);
        if units_per_em == 0.0 {
            return Err(head.wrong("says that letters have no size"));
        }
        let long_loca = match head.u16(50)? {
            0 => false,
            1 => true,
            _ => return Err(head.wrong("gives an unknown kind of letter list")),
        };
        let glyphs = table(&data, &tables, "maxp")?.u16(4)?;
        let hhea = table(&data, &tables, "hhea")?;
        let widths = hhea.u16(34)?;
        if widths == 0 || widths > glyphs {
            return Err(hhea.wrong("gives a wrong number of widths"));
        }
        let kerning = match optional(&data, &tables, "kern")? {
            Some(kern) => Kerning::read(kern)?,
            None => Kerning::default(),
        };
        let cff = match (optional(&data, &tables, "CFF ")?, optional(&data, &tables, "CFF2")?) {
            (_, Some(cff)) => Some(Cff::read(cff, units_per_em, true)?),
            (Some(cff), None) => Some(Cff::read(cff, units_per_em, false)?),
            (None, None) if has(&tables, "glyf") => None,
            (None, None) => return glyf::none(),
        };
        let name = optional(&data, &tables, "name")?;
        let variation = match optional(&data, &tables, "fvar")? {
            Some(fvar) => Variation::read(fvar, optional(&data, &tables, "avar")?, name)?,
            None => Variation::default(),
        };
        let os2 = table(&data, &tables, "OS/2")?;
        let style = match name {
            Some(name) => style(name, os2)?,
            None => style(Bytes::new(&[0; 6], "name"), os2)?,
        };
        let measures = Measures {
            ascent: f64::from(hhea.i16(4)?),
            descent: -f64::from(hhea.i16(6)?),
            line_gap: f64::from(hhea.i16(8)?),
            average_width: f64::from(os2.i16(2)?),
        };
        let characters = CharacterMap::read(table(&data, &tables, "cmap")?)?;
        let values: Vec<f64> = variation.axes.iter().map(|axis| axis.usual).collect();
        let place = vec![0.0; values.len()];
        let mut face = Face {
            units_per_em,
            measures,
            usual_measures: measures,
            extras: Extras::default(),
            style,
            glyphs,
            long_loca,
            widths,
            characters,
            kerning,
            cff,
            programs: None,
            variation,
            values,
            place,
            tables,
            data: Arc::new(data),
        };
        face.follow()?;
        Ok(face)
    }

    pub(crate) fn table(&self, tag: &'static str) -> Result<Bytes<'_>> {
        table(&self.data, &self.tables, tag)
    }

    pub(crate) fn optional(&self, tag: &'static str) -> Result<Option<Bytes<'_>>> {
        optional(&self.data, &self.tables, tag)
    }

    /// How many letters the font has. Their numbers run from 0; number 0 is drawn for a character that is missing.
    pub fn glyphs(&self) -> u16 {
        self.glyphs
    }

    /// The letter for a character followed by a variation selector (U+FE00 to U+FE0F, U+E0100 to U+E01EF, format 14 of
    /// table `cmap`), `None` when the font lists no such pair.
    pub fn glyph_variant(&self, character: char, selector: char) -> Option<u16> {
        self.characters.variant(character, selector)
    }

    /// Where the outline begins at the usual place, from the letter's origin.
    pub(crate) fn default_bearing(&self, glyph: u16) -> Result<i16> {
        let (glyph, widths) = (usize::from(glyph), usize::from(self.widths));
        self.table("hmtx")?.i16(if glyph < widths { 4 * glyph + 2 } else { 2 * (widths + glyph) })
    }

    /// The width at the usual place.
    pub(crate) fn default_advance(&self, glyph: u16) -> Result<f64> {
        let last = self.widths - 1;
        Ok(f64::from(self.table("hmtx")?.u16(4 * usize::from(glyph.min(last)))?))
    }

    /// The outline as the file has it, at the place of the face: of a variable font the points are not rounded to whole
    /// units, as the font's instancers do. [`Font::outline`] runs the font's programs, which move some points of a few
    /// fonts.
    pub fn plain_outline(&self, glyph: u16) -> Result<Outline> {
        self.check(glyph)?;
        match &self.cff {
            Some(cff) => cff.outline(self.table(if cff.two { "CFF2" } else { "CFF " })?, glyph, &self.place),
            None => glyf::outline(self, glyph, None),
        }
    }

    /// The top of the box of a letter at the usual place.
    pub(crate) fn usual_top(&self, glyph: u16) -> Result<f64> {
        match &self.cff {
            Some(cff) => {
                let outline = cff.outline(self.table(if cff.two { "CFF2" } else { "CFF " })?, glyph, &[])?;
                Ok(outline.bounds().map_or(0.0, |(_, high)| high.y))
            }
            None => glyf::top(self, glyph),
        }
    }

    /// How far the four points at the sides of a letter have moved: where it begins and ends, its top and its bottom.
    pub(crate) fn side_changes(&self, glyph: u16) -> Result<[Vec2; 4]> {
        match &self.cff {
            Some(_) => Ok([Vec2::ZERO; 4]),
            None => glyf::side_changes(self, glyph),
        }
    }

    pub(crate) fn check(&self, glyph: u16) -> Result<()> {
        if glyph < self.glyphs {
            Ok(())
        } else {
            error(format!("the font is damaged: it has no letter number {glyph}"))
        }
    }

    /// Runs the font's programs for itself and for its size, which is one pixel for each unit, at the face's place.
    pub(super) fn run_programs(&self) -> Result<Programs> {
        let program = |tag| -> Result<&[u8]> { Ok(self.optional(tag)?.map_or(&[][..], Bytes::all)) };
        let maxp = self.table("maxp")?;
        let limit = |at: usize| maxp.u16(at).map(usize::from);
        let limits =
            Limits { points: limit(16)?, stored: limit(18)?, functions: limit(20)?, size: self.units_per_em as i32 };
        let mut distances = Vec::new();
        if let Some(cvt) = self.optional("cvt ")? {
            for i in 0..cvt.len() / 2 {
                distances.push(f64::from(cvt.i16(2 * i)?));
            }
        }
        if self.moved_in_space()
            && let Some(cvar) = self.optional("cvar")?
        {
            glyf::vary_distances(cvar, &mut distances, &self.place)?;
        }
        // In 64ths of a pixel, as the programs count.
        let distances = distances.iter().map(|&v| (v * 64.0).round() as i32).collect();
        let place = self.place.iter().map(|&v| (v * 16384.0).round() as i32).collect();
        Programs::new(program("fpgm")?, program("prep")?, distances, place, limits)
    }
}

impl Font for Face {
    fn glyph(&self, character: char) -> Option<u16> {
        self.characters.glyph(character)
    }

    fn advance(&self, glyph: u16) -> Result<f64> {
        self.check(glyph)?;
        let usual = self.default_advance(glyph)?;
        if !self.moved_in_space() {
            return Ok(usual);
        }
        if let Some(table) = self.optional("HVAR")?
            && let Some(change) = table_change(table, 8, false, usize::from(glyph), &self.place)?
        {
            return Ok(usual + change);
        }
        let [begin, end, ..] = self.side_changes(glyph)?;
        Ok(usual + end.x - begin.x)
    }

    // From table 'kern', as Fusion does it.
    fn kerning(&self, left: u16, right: u16) -> f64 {
        self.kerning.of(left, right)
    }

    fn outline(&self, glyph: u16) -> Result<Outline> {
        self.check(glyph)?;
        match &self.programs {
            None => self.plain_outline(glyph),
            Some(Ok(programs)) => glyf::outline(self, glyph, Some(programs)),
            Some(Err(error)) => Err(error.clone()),
        }
    }

    fn measures(&self) -> Measures {
        self.measures
    }

    fn em(&self) -> f64 {
        self.units_per_em
    }

    fn bands(&self) -> [Option<Band>; 2] {
        let extras = self.extras();
        [extras.underline, extras.strikeout]
    }

    fn shaped(&self, run: &Run) -> Result<Vec<Set>> {
        shape::shaped(self, run)
    }
}
/// Where the faces of a file begin: several in a collection, otherwise one.
pub(crate) fn starts(file: Bytes<'_>) -> Result<Vec<usize>> {
    if file.len() < 4 || file.part(0, 4)?.all() != b"ttcf" {
        return Ok(vec![0]);
    }
    let count = file.u32(8)? as usize;
    let mut out = Vec::new();
    for i in 0..count {
        out.push(file.u32(12 + 4 * i)? as usize);
    }
    Ok(out)
}

/// The list of tables at the start of a face.
pub(crate) fn tables(face: Bytes<'_>) -> Result<Vec<Table>> {
    if face.len() < 12 {
        return error("the file isn't a font");
    }
    let kind = face.part(0, 4)?.all();
    if kind != [0, 1, 0, 0] && kind != b"OTTO" && kind != b"true" {
        return error("the file isn't a font");
    }
    let count = usize::from(face.u16(4)?);
    let mut out = Vec::new();
    for i in 0..count {
        let entry = face.part(12 + 16 * i, 16)?;
        let tag = entry.all();
        out.push(Table {
            tag: [tag[0], tag[1], tag[2], tag[3]],
            start: entry.u32(8)? as usize,
            length: entry.u32(12)? as usize,
        });
    }
    Ok(out)
}

fn has(tables: &[Table], tag: &str) -> bool {
    tables.iter().any(|table| table.tag == tag.as_bytes())
}

/// A table that the font may have.
fn optional<'a>(data: &'a [u8], tables: &[Table], tag: &'static str) -> Result<Option<Bytes<'a>>> {
    for table in tables {
        if table.tag == tag.as_bytes() {
            return Ok(Some(Bytes::new(data, tag).part(table.start, table.length)?));
        }
    }
    Ok(None)
}

fn table<'a>(data: &'a [u8], tables: &[Table], tag: &'static str) -> Result<Bytes<'a>> {
    optional(data, tables, tag)?.ok_or(Error::refused(format!("the font is damaged: table '{tag}' is missing")))
}

/// What the face is called, from tables 'name' and 'OS/2'.
pub(crate) fn style(name: Bytes<'_>, os2: Bytes<'_>) -> Result<Style> {
    let selection = os2.u16(62)?;
    Ok(Style {
        family: name_of(name, 1)?,
        wide_family: name_of(name, 16)?,
        bold: selection & 0x20 != 0,
        italic: selection & 0x01 != 0,
    })
}

/// The name with this number: the English one, or the first that can be read.
pub(crate) fn name_of(name: Bytes<'_>, wanted: u16) -> Result<Option<String>> {
    let (count, texts) = (usize::from(name.u16(2)?), usize::from(name.u16(4)?));
    let mut found = None;
    for i in 0..count {
        let entry = name.part(6 + 12 * i, 12)?;
        if entry.u16(6)? != wanted {
            continue;
        }
        let text = name.part(texts + usize::from(entry.u16(10)?), usize::from(entry.u16(8)?))?.all();
        let (platform, language) = (entry.u16(0)?, entry.u16(4)?);
        let text = match platform {
            0 | 3 => {
                let mut units = Vec::new();
                for &unit in text.as_chunks::<2>().0 {
                    units.push(u16::from_be_bytes(unit));
                }
                String::from_utf16(&units).ok()
            }
            // Of the Macintosh's own characters, only those that are the same everywhere.
            1 if text.is_ascii() => String::from_utf8(text.to_vec()).ok(),
            _ => None,
        };
        let Some(text) = text else { continue };
        if (platform, language) == (3, 0x409) {
            return Ok(Some(text));
        }
        if found.is_none() || (platform, language) == (1, 0) {
            found = Some(text);
        }
    }
    Ok(found)
}
