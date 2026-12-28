// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a font says for styles beyond the lines of text: the underline, the line that strikes out, the slant, the heights
//! of capitals and small letters, and the measures for upright text.

use super::bytes::Bytes;
use super::store::{Store, mapped};
use super::variation::Variation;
use super::{Result, error};
use num::Vec2;
pub use sketch::letters::Band;
use sketch::letters::{Font, Outline};

use super::face::Face;

/// The measures for text that runs from top to bottom (table `vhea`): how far a column reaches to the right and to the left
/// of its middle, and the room between two columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertical {
    /// To the right of the middle of the column.
    pub ascent: f64,
    /// To the left, as a positive number.
    pub descent: f64,
    /// Between two columns.
    pub gap: f64,
}

/// What a font says for styles. Lengths are in the font's units. A font that says nothing about a thing has `None` there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Extras {
    /// The line under the text (table `post`).
    pub underline: Option<Band>,
    /// The line through the text (table `OS/2`).
    pub strikeout: Option<Band>,
    /// The angle of upright strokes from the vertical, in radians, counter-clockwise: below 0 for letters that lean to the
    /// right (`post.italicAngle`).
    pub slant: f64,
    /// The height of capitals.
    pub capitals: Option<f64>,
    /// The height of small letters without ascenders (the x-height).
    pub small: Option<f64>,
    /// The measures for upright text.
    pub vertical: Option<Vertical>,
}

/// Reads the extras of the usual place; `change` gives what a tag of `MVAR` has moved by.
pub(crate) fn read(
    post: Option<Bytes<'_>>,
    os2: Bytes<'_>,
    vhea: Option<Bytes<'_>>,
    change: &dyn Fn(&[u8; 4]) -> Result<f64>,
) -> Result<Extras> {
    let mut out = Extras::default();
    if let Some(post) = post {
        out.slant = (f64::from(post.u32(4)? as i32) / 65536.0).to_radians();
        // The OpenType text says that 'underlinePosition' is the TOP of the line. The PostScript fonts that the number
        // comes from meant its middle by it, and FreeType takes the number as the top, as here.
        let (top, thickness) =
            (f64::from(post.i16(8)?) + change(b"undo")?, f64::from(post.i16(10)?) + change(b"unds")?);
        out.underline = band(top, thickness);
    }
    let (size, top) = (f64::from(os2.i16(26)?) + change(b"strs")?, f64::from(os2.i16(28)?) + change(b"stro")?);
    out.strikeout = band(top, size);
    // Heights came with version 2 of the table.
    if os2.u16(0)? >= 2 && os2.len() >= 90 {
        let height = |at: usize, tag: &[u8; 4]| -> Result<Option<f64>> {
            let value = os2.i16(at)?;
            Ok(if value > 0 { Some(f64::from(value) + change(tag)?) } else { None })
        };
        out.small = height(86, b"xhgt")?;
        out.capitals = height(88, b"cpht")?;
    }
    if let Some(vhea) = vhea {
        out.vertical = Some(Vertical {
            ascent: f64::from(vhea.i16(4)?),
            descent: -f64::from(vhea.i16(6)?),
            gap: f64::from(vhea.i16(8)?),
        });
    }
    Ok(out)
}

fn band(top: f64, thickness: f64) -> Option<Band> {
    if thickness > 0.0 { Some(Band { middle: top - thickness / 2.0, thickness }) } else { None }
}

/// What a tag of table `MVAR` has moved by at `place`: 0 for a tag that it doesn't list.
pub(crate) fn change(mvar: Option<Bytes<'_>>, tag: &[u8; 4], place: &[f64]) -> Result<f64> {
    let Some(mvar) = mvar else { return Ok(0.0) };
    if mvar.u16(0)? != 1 {
        return error("the font's table 'MVAR' has a version that this program doesn't read");
    }
    let (size, count) = (usize::from(mvar.u16(6)?), usize::from(mvar.u16(8)?));
    let store = usize::from(mvar.u16(10)?);
    if store == 0 {
        return Ok(0.0);
    }
    if size < 8 && count > 0 {
        return Err(mvar.wrong("has records of a wrong size"));
    }
    for i in 0..count {
        let record = mvar.part(12 + i * size, 8)?;
        if record.part(0, 4)?.all() == tag {
            return Store::read(mvar.from(store)?)?.delta(record.u16(4)?, record.u16(6)?, place);
        }
    }
    Ok(0.0)
}

/// The change of one of the mapped numbers of `HVAR` or `VVAR`: the map's place is at `map_at` in the head. `None` when the
/// table has no such map and `needs_map` says that it must.
pub(crate) fn table_change(
    table: Bytes<'_>,
    map_at: usize,
    needs_map: bool,
    item: usize,
    place: &[f64],
) -> Result<Option<f64>> {
    if table.u16(0)? != 1 {
        return Err(table.wrong("has a version that this program doesn't read"));
    }
    let map = table.u32(map_at)? as usize;
    if map == 0 && needs_map {
        return Ok(None);
    }
    let (outer, inner) = mapped(table, map, item)?;
    let store = Store::read(table.from(table.u32(4)? as usize)?)?;
    Ok(Some(store.delta(outer, inner, place)?))
}

impl Face {
    /// What the font says for styles.
    pub fn extras(&self) -> Extras {
        self.extras
    }

    /// The family by which Windows and Fusion know the face (name 1).
    pub fn family(&self) -> Option<&str> {
        self.style.family.as_deref()
    }

    /// Whether the face is bold. At a place of a variable font with a weight axis: a weight of 600 or more.
    pub fn bold(&self) -> bool {
        match self.moved_value("wght") {
            Some(weight) => weight >= 600.0,
            None => self.style.bold,
        }
    }

    /// Whether the face is italic or oblique. At a place of a variable font that has an axis for it: what that axis says.
    pub fn italic(&self) -> bool {
        if let Some(italic) = self.moved_value("ital") {
            return italic >= 0.5;
        }
        match self.moved_value("slnt") {
            Some(angle) => angle != 0.0,
            None => self.style.italic,
        }
    }

    /// The value of an axis that stands somewhere else than usual.
    fn moved_value(&self, tag: &str) -> Option<f64> {
        let Variation { axes, .. } = &self.variation;
        let i = axes.iter().position(|axis| axis.tag == tag)?;
        let value = *self.values.get(i)?;
        if value == axes[i].usual { None } else { Some(value) }
    }

    /// How far the next letter of upright text stands below this one, `None` for a font without upright measures (table
    /// `vmtx`). At a place of a variable font it comes from `VVAR`, else from the points at the top and bottom of the
    /// letter.
    pub fn advance_down(&self, glyph: u16) -> Result<Option<f64>> {
        self.check(glyph)?;
        let Some((heights, long)) = self.upright()? else { return Ok(None) };
        let base = f64::from(heights.u16(4 * usize::from(glyph.min(long - 1)))?);
        if !self.moved_in_space() {
            return Ok(Some(base));
        }
        if let Some(table) = self.optional("VVAR")?
            && let Some(change) = table_change(table, 8, false, usize::from(glyph), &self.place)?
        {
            return Ok(Some(base + change));
        }
        let [_, _, top, bottom] = self.side_changes(glyph)?;
        Ok(Some(base + top.y - bottom.y))
    }

    /// Where a letter hangs in upright text: the point, from the letter's origin in level text, that goes on the line of
    /// the column. It lies in the middle of the letter's width. `None` for a font without upright measures.
    pub fn top_origin(&self, glyph: u16) -> Result<Option<Vec2>> {
        self.check(glyph)?;
        let x = self.advance(glyph)? / 2.0;
        if let Some(origins) = self.optional("VORG")? {
            let mut y = f64::from(origins.i16(4)?);
            for i in 0..usize::from(origins.u16(6)?) {
                if origins.u16(8 + 4 * i)? == glyph {
                    y = f64::from(origins.i16(10 + 4 * i)?);
                    break;
                }
            }
            if self.moved_in_space()
                && let Some(table) = self.optional("VVAR")?
            {
                y += table_change(table, 20, true, usize::from(glyph), &self.place)?.unwrap_or(0.0);
            }
            return Ok(Some(Vec2::new(x, y)));
        }
        let Some((heights, long)) = self.upright()? else { return Ok(None) };
        let (glyph_at, long) = (usize::from(glyph), usize::from(long));
        let bearing = heights.i16(if glyph_at < long { 4 * glyph_at + 2 } else { 2 * (long + glyph_at) })?;
        // The top of the letter's box at the usual place, moved as the point at the top of the letter moves.
        let usual = self.usual_top(glyph)?;
        let change = if self.moved_in_space() { self.side_changes(glyph)?[2].y } else { 0.0 };
        Ok(Some(Vec2::new(x, usual + f64::from(bearing) + change)))
    }

    /// Table 'vmtx' and the number of letters with a height of their own.
    fn upright(&self) -> Result<Option<(Bytes<'_>, u16)>> {
        let (Some(head), Some(heights)) = (self.optional("vhea")?, self.optional("vmtx")?) else { return Ok(None) };
        let long = head.u16(34)?;
        if long == 0 || long > self.glyphs() {
            return Err(head.wrong("gives a wrong number of heights"));
        }
        Ok(Some((heights, long)))
    }

    /// Where the outline begins, from the letter's origin, at the place of a variable font.
    pub fn left_bearing(&self, glyph: u16) -> Result<f64> {
        self.check(glyph)?;
        let usual = f64::from(self.default_bearing(glyph)?);
        if !self.moved_in_space() {
            return Ok(usual);
        }
        if let Some(table) = self.optional("HVAR")?
            && let Some(change) = table_change(table, 12, true, usize::from(glyph), &self.place)?
        {
            return Ok(usual + change);
        }
        let low = |outline: Outline| outline.bounds().map(|(low, _)| low.x);
        Ok(low(self.plain_outline(glyph)?).unwrap_or(usual))
    }
}
