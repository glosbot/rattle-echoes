// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Tables 'CFF ' and 'CFF2': PostScript outlines, of lines and cubic curves. This module finds the programs of the letters;
//! `charstring` runs them.

use super::bytes::Bytes;
use super::charstring;
use super::dict::Dictionary;
use super::store::Store;
use super::{Result, error, standard};
use num::Vec2;
use sketch::letters::{Contour, Outline, Piece};

/// Where the parts of the table lie.
#[derive(Clone, Debug)]
pub(crate) struct Cff {
    /// 'CFF2': the form for variable fonts.
    pub(super) two: bool,
    letters: List,
    pub(super) global: List,
    /// The groups of letters. A font without groups has one.
    groups: Vec<Group>,
    /// Where the table begins that gives each letter its group.
    select: Option<usize>,
    /// Where the store of variations begins ('CFF2').
    store: Option<usize>,
    /// The number of each letter's name, for letters that are built from two others: the format of the list and its place.
    /// 0, 1 and 2 are lists that the format itself has.
    names: usize,
}

/// What the letters of a group share.
#[derive(Clone, Debug)]
pub(super) struct Group {
    pub subroutines: List,
    /// The part of the store that `blend` uses when a letter says nothing else.
    pub variations: u16,
    /// From the numbers of a letter's program to font units: `x' = a x + c y + e`, `y' = b x + d y + f`.
    matrix: [f64; 6],
}

/// A list of pieces of data: an 'INDEX' of the format. Its places count from the start of the table.
#[derive(Clone, Copy, Debug)]
pub(super) struct List {
    count: usize,
    offsets: usize,
    size: usize,
    /// One byte before the first piece, since offsets count from 1.
    base: usize,
}

impl List {
    const EMPTY: List = List { count: 0, offsets: 0, size: 1, base: 0 };

    /// The list that begins at `at`, and where it ends. `wide` is 'CFF2', whose lists count with 4 bytes instead of 2.
    fn read(cff: Bytes<'_>, at: usize, wide: bool) -> Result<(List, usize)> {
        let (count, head) = if wide { (cff.u32(at)? as usize, 4) } else { (usize::from(cff.u16(at)?), 2) };
        if count == 0 {
            return Ok((List::EMPTY, at + head));
        }
        if count > cff.len() {
            return Err(cff.wrong("has a list that is longer than the table"));
        }
        let size = usize::from(cff.u8(at + head)?);
        if size == 0 || size > 4 {
            return Err(cff.wrong("has a list with a wrong offset size"));
        }
        let offsets = at + head + 1;
        let list = List { count, offsets, size, base: offsets + (count + 1) * size - 1 };
        let end = list.base + cff.uint(offsets + count * size, size)?;
        Ok((list, end))
    }

    fn get<'a>(&self, cff: Bytes<'a>, i: usize) -> Result<Bytes<'a>> {
        if i >= self.count {
            return Err(cff.wrong("asks for a piece that a list doesn't have"));
        }
        let start = cff.uint(self.offsets + i * self.size, self.size)?;
        let end = cff.uint(self.offsets + (i + 1) * self.size, self.size)?;
        if start == 0 || end < start {
            return Err(cff.wrong("has a list that isn't in order"));
        }
        cff.part(self.base + start, end - start)
    }

    /// A subroutine by the number in a letter's program, which is shifted so that short numbers do for most.
    pub fn subroutine<'a>(&self, cff: Bytes<'a>, number: f64) -> Result<Bytes<'a>> {
        let shift = if self.count < 1240 {
            107.0
        } else if self.count < 33900 {
            1131.0
        } else {
            32768.0
        };
        let i = number + shift;
        if i < 0.0 { Err(cff.wrong("calls a subroutine that doesn't exist")) } else { self.get(cff, i as usize) }
    }
}

const OP_CHARSTRING_TYPE: u16 = 12 << 8 | 6;
const OP_MATRIX: u16 = 12 << 8 | 7;
const OP_ROS: u16 = 12 << 8 | 30;
const OP_GROUPS: u16 = 12 << 8 | 36;
const OP_SELECT: u16 = 12 << 8 | 37;

impl Cff {
    /// Reads the table `CFF ` (`two` false) or `CFF2`.
    pub fn read(cff: Bytes<'_>, units_per_em: f64, two: bool) -> Result<Cff> {
        if cff.u8(0)? != if two { 2 } else { 1 } {
            return error("the font's table 'CFF ' has a version that this program doesn't read");
        }
        let header = usize::from(cff.u8(2)?);
        let (top, global) = if two {
            let length = usize::from(cff.u16(3)?);
            let (global, _) = List::read(cff, header + length, true)?;
            (cff.part(header, length)?, global)
        } else {
            let (_, at) = List::read(cff, header, false)?; // the names
            let (tops, at) = List::read(cff, at, false)?;
            let (_, at) = List::read(cff, at, false)?; // texts
            let (global, _) = List::read(cff, at, false)?;
            (tops.get(cff, 0)?, global)
        };
        // The store is needed to read the dictionaries of 'CFF2', and the top dictionary says where it is.
        let store = if two {
            // A first reading only for the place of the store: the top dictionary has no variations.
            Dictionary::read(top, None)?.place(cff, 24)?
        } else {
            None
        };
        let variations = match store {
            Some(at) => Some(Store::read(cff.from(at + 2)?)?),
            None => None,
        };
        let top = Dictionary::read(top, variations)?;
        let grouped = two || top.get(OP_ROS).is_some();
        if top.get(OP_CHARSTRING_TYPE).is_some_and(|kind| kind != [2.0]) {
            return error("the font's letters are programs of a kind that this program doesn't read");
        }
        let at = top.place(cff, 17)?.ok_or(cff.wrong("has no letters"))?;
        let (letters, _) = List::read(cff, at, two)?;
        let matrix = matrix(cff, &top)?;
        let mut groups = Vec::new();
        let mut select = None;
        if let Some(at) = top.place(cff, OP_GROUPS)? {
            let (dictionaries, _) = List::read(cff, at, two)?;
            for i in 0..dictionaries.count {
                let own = Dictionary::read(dictionaries.get(cff, i)?, variations)?;
                let own_matrix = self::matrix(cff, &own)?;
                let mut group = group(cff, &own, variations, two)?;
                group.matrix = scaled(joined(own_matrix, matrix), units_per_em)?;
                groups.push(group);
            }
            select = match top.place(cff, OP_SELECT)? {
                Some(at) => Some(at),
                // 'CFF2' may leave it out when there is one group.
                None if two && groups.len() == 1 => None,
                None => return Err(cff.wrong("doesn't say which group a letter is in")),
            };
        } else if grouped {
            return Err(cff.wrong("has no groups of letters"));
        } else {
            let mut group = group(cff, &top, variations, two)?;
            group.matrix = scaled(matrix, units_per_em)?;
            groups.push(group);
        }
        let names = if grouped { None } else { top.place(cff, 15)? };
        Ok(Cff { two, letters, global, groups, select, store, names: names.unwrap_or(0) })
    }

    pub(super) fn store<'a>(&self, cff: Bytes<'a>) -> Result<Option<Store<'a>>> {
        match self.store {
            Some(at) => Ok(Some(Store::read(cff.from(at + 2)?)?)),
            None => Ok(None),
        }
    }

    pub fn outline(&self, cff: Bytes<'_>, glyph: u16, place: &[f64]) -> Result<Outline> {
        let (outline, built) = self.drawn(cff, glyph, place)?;
        let Some(built) = built else { return Ok(outline) };
        // A letter built from two others: the first at its place, the second moved.
        let [x, y, base, accent] = built;
        let mut out = Vec::new();
        for (code, by) in [(base, Vec2::ZERO), (accent, Vec2::new(x, y))] {
            let part = self.letter_of_code(cff, code)?;
            let (outline, built) = self.drawn(cff, part, place)?;
            if built.is_some() {
                return Err(cff.wrong("builds a letter from one that is itself built"));
            }
            // The step is in the numbers of the letter's program, as its points are.
            let [a, b, c, d, ..] = self.group(cff, glyph)?.matrix;
            let by = Vec2::new(a * by.x + c * by.y, b * by.x + d * by.y);
            out.extend(outline.contours.into_iter().map(|contour| mapped(contour, |p| p + by)));
        }
        Ok(Outline { contours: out })
    }

    fn group(&self, cff: Bytes<'_>, glyph: u16) -> Result<&Group> {
        let number = match self.select {
            Some(at) => group_of(cff.from(at)?, glyph)?,
            None => 0,
        };
        self.groups.get(number).ok_or(cff.wrong("names a group of letters that it doesn't have"))
    }

    /// The outline of a letter's own program, and what it says it is built from instead.
    fn drawn(&self, cff: Bytes<'_>, glyph: u16, place: &[f64]) -> Result<(Outline, Option<[f64; 4]>)> {
        let group = self.group(cff, glyph)?;
        let program = self.letters.get(cff, usize::from(glyph))?;
        let store = self.store(cff)?;
        let (outline, built) = charstring::run(self, cff, group, store, place, program)?;
        let [a, b, c, d, e, f] = group.matrix;
        if group.matrix == [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] {
            return Ok((outline, built));
        }
        let to = |p: Vec2| Vec2::new(a * p.x + c * p.y + e, b * p.x + d * p.y + f);
        let contours = outline.contours.into_iter().map(|contour| mapped(contour, to)).collect();
        Ok((Outline { contours }, built))
    }

    /// The letter that the standard encoding gives this code, by the letters' names.
    fn letter_of_code(&self, cff: Bytes<'_>, code: f64) -> Result<u16> {
        let number =
            if (0.0..256.0).contains(&code) && code.fract() == 0.0 { standard::name_number(code as u8) } else { None };
        let number = number.ok_or(cff.wrong("builds a letter from a code that the standard encoding doesn't have"))?;
        let missing = || cff.wrong("builds a letter from one that it doesn't have");
        let at = self.names;
        if at == 0 {
            // The list of the standard: letter and name have the same number up to 228.
            return if usize::from(number) < self.letters.count { Ok(number) } else { Err(missing()) };
        }
        if at < 3 {
            return error("the font builds letters from others by a list of names that this program doesn't have");
        }
        let format = cff.u8(at)?;
        let mut glyph = 1;
        let mut here = at + 1;
        while glyph < self.letters.count {
            let first = cff.u16(here)?;
            let more = match format {
                0 => 0,
                1 => usize::from(cff.u8(here + 2)?),
                2 => usize::from(cff.u16(here + 2)?),
                _ => return Err(cff.wrong("lists the names of its letters in an unknown way")),
            };
            if usize::from(number) >= usize::from(first) && usize::from(number) <= usize::from(first) + more {
                let found = glyph + usize::from(number - first);
                return u16::try_from(found).map_err(|_| missing());
            }
            glyph += more + 1;
            here += if format == 0 { 2 } else { 2 + usize::from(format) };
        }
        Err(missing())
    }
}

/// The contour with every point moved.
fn mapped(contour: Contour, to: impl Fn(Vec2) -> Vec2) -> Contour {
    let pieces = contour.pieces.into_iter().map(|piece| match piece {
        Piece::Line(a) => Piece::Line(to(a)),
        Piece::Quadratic(a, b) => Piece::Quadratic(to(a), to(b)),
        Piece::Cubic(a, b, c) => Piece::Cubic(to(a), to(b), to(c)),
    });
    Contour { pieces: pieces.collect(), start: to(contour.start) }
}

/// The dictionary's FontMatrix, if it has one.
fn matrix(cff: Bytes<'_>, dictionary: &Dictionary) -> Result<Option<[f64; 6]>> {
    match dictionary.get(OP_MATRIX) {
        None => Ok(None),
        Some(&[a, b, c, d, e, f]) => Ok(Some([a, b, c, d, e, f])),
        Some(_) => Err(cff.wrong("has a FontMatrix without six numbers")),
    }
}

/// The matrix of a group, applied first, and then the font's own.
fn joined(first: Option<[f64; 6]>, then: Option<[f64; 6]>) -> Option<[f64; 6]> {
    match (first, then) {
        (Some([a, b, c, d, e, f]), Some([p, q, r, s, t, u])) => {
            Some([p * a + r * b, q * a + s * b, p * c + r * d, q * c + s * d, p * e + r * f + t, q * e + s * f + u])
        }
        (one, other) => one.or(other),
    }
}

/// How far from 1 a FontMatrix times units per em may be and still mean 1: the number is written with a few digits.
const ROUNDED: f64 = 5e-5;

/// From a letter's numbers to font units. A font without a FontMatrix has its numbers in font units already.
fn scaled(matrix: Option<[f64; 6]>, units_per_em: f64) -> Result<[f64; 6]> {
    let Some(matrix) = matrix else { return Ok([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]) };
    // A matrix such as 1/2048 is written with a few digits (Inter's is off by 3 in a million): what is this near to 1 is
    // meant as 1.
    let out = matrix.map(|v| {
        let v = v * units_per_em;
        if (v - 1.0).abs() < ROUNDED {
            1.0
        } else if v.abs() < 1e-9 {
            0.0
        } else {
            v
        }
    });
    let [a, b, c, d, ..] = out;
    let size = a.abs().max(b.abs()).max(c.abs()).max(d.abs());
    if !out.iter().all(|v| v.is_finite()) || !((a * d - b * c).abs() > 1e-9 * size * size) {
        return error("the font's FontMatrix flattens its letters");
    }
    Ok(out)
}

/// The subroutines and the part of the store of a group, from its dictionary's private part.
fn group(cff: Bytes<'_>, dictionary: &Dictionary, store: Option<Store<'_>>, two: bool) -> Result<Group> {
    let mut out = Group { subroutines: List::EMPTY, variations: 0, matrix: [0.0; 6] };
    let Some(place) = dictionary.get(18) else {
        return Ok(out);
    };
    let size = cff.len() as f64;
    if place.len() != 2 || place[0] < 0.0 || place[0] > size || place[1] < 0.0 || place[1] > size {
        return Err(cff.wrong("has a wrong place for its private part"));
    }
    let start = place[1] as usize;
    let private = Dictionary::read(cff.part(start, place[0] as usize)?, store)?;
    if let Some(&[number]) = private.get(22) {
        out.variations = number as u16;
    }
    if let Some(at) = private.place(cff, 19)? {
        // This place counts from the private part.
        out.subroutines = List::read(cff, start + at, two)?.0;
    }
    Ok(out)
}

fn group_of(select: Bytes<'_>, glyph: u16) -> Result<usize> {
    match select.u8(0)? {
        0 => Ok(usize::from(select.u8(1 + usize::from(glyph))?)),
        3 => {
            let ranges = usize::from(select.u16(1)?);
            for i in 0..ranges {
                if glyph >= select.u16(3 + 3 * i)? && glyph < select.u16(6 + 3 * i)? {
                    return Ok(usize::from(select.u8(5 + 3 * i)?));
                }
            }
            Err(select.wrong("has a letter in no group"))
        }
        4 => {
            let ranges = select.u32(1)? as usize;
            for i in 0..ranges {
                let at = 5 + 6 * i;
                if u32::from(glyph) >= select.u32(at)? && u32::from(glyph) < select.u32(at + 6)? {
                    return Ok(usize::from(select.u16(at + 4)?));
                }
            }
            Err(select.wrong("has a letter in no group"))
        }
        _ => Err(select.wrong("lists the groups of its letters in an unknown way")),
    }
}
