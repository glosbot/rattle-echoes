// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Tables: columns with names, rows of words, and their CSV.

use super::builder::Sheet;
use super::fit;
use super::free::free_place_near;
use super::rect::Rect;
use crate::ink::{Anchor, Ink, Pen};
use num::{Error, Result, Vec2};

/// The room between the words of a cell and its borders, in millimetres.
const PAD: f64 = 1.5;

/// Where the words of a column stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// At the left border.
    Left,
    /// In the middle.
    Middle,
    /// At the right border, as for numbers.
    Right,
}

/// A column of a table.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    /// Its name, in the header.
    pub title: String,
    /// In millimetres; 0 for the width of its widest words.
    pub width: f64,
    /// Where its words stand.
    pub align: Align,
}

impl Column {
    /// A column with a name, a width (0: from the words) and an alignment.
    pub fn new(title: impl Into<String>, width: f64, align: Align) -> Column {
        Column { title: title.into(), width, align }
    }
}

/// Where the header of a table stands and how one reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// The header on top, the first row under it.
    Down,
    /// The header at the bottom, the first row over it: as parts lists over a title block (ISO 7573).
    Up,
}

/// A table of words.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// Its columns, from left to right.
    pub columns: Vec<Column>,
    /// Its rows, each with one entry for each column.
    pub rows: Vec<Vec<String>>,
    /// The height of a row, in millimetres.
    pub row: f64,
    /// The height of the header, in millimetres.
    pub header: f64,
    /// The height of the letters, in millimetres. Words that don't fit are made smaller, down to 2.5 mm, then refused.
    pub letters: f64,
}

impl Table {
    /// A table without rows: rows of 6 mm, a header of 8 mm, letters of 3.5 mm.
    pub fn new(columns: Vec<Column>) -> Table {
        Table { columns, rows: Vec::new(), row: 6.0, header: 8.0, letters: 3.5 }
    }

    fn check(&self) -> Result<()> {
        if self.columns.is_empty() {
            return Err(Error::argument("a table needs a column"));
        }
        if self.rows.iter().any(|row| row.len() != self.columns.len()) {
            return Err(Error::argument("each row of a table has one entry for each column"));
        }
        let size = |v: f64| v > 0.0 && v.is_finite();
        let widths = self.columns.iter().all(|c| c.width >= 0.0 && c.width.is_finite());
        if !(size(self.letters) && self.row >= self.letters && self.header >= self.letters && widths) {
            return Err(Error::argument("rows are at least as high as their letters, widths are 0 or more"));
        }
        if !(self.row.is_finite() && self.header.is_finite()) {
            return Err(Error::argument("the heights of a table are numbers"));
        }
        Ok(())
    }

    /// The widths of the columns, those of 0 worked out from their words.
    pub fn widths(&self) -> Result<Vec<f64>> {
        self.check()?;
        let width = |(i, column): (usize, &Column)| {
            if column.width > 0.0 {
                return Ok(column.width);
            }
            let mut widest = fit::width(&column.title, self.letters)?;
            for row in &self.rows {
                widest = widest.max(fit::width(&row[i], self.letters)?);
            }
            Ok(widest + 2.0 * PAD)
        };
        self.columns.iter().enumerate().map(width).collect()
    }

    /// The width and the height of the whole table.
    pub fn size(&self) -> Result<Vec2> {
        let width: f64 = self.widths()?.iter().sum();
        Ok(Vec2::new(width, self.header + self.row * self.rows.len() as f64))
    }

    /// The table with its lower left corner at `at`.
    pub fn ink(&self, at: Vec2, reading: Reading) -> Result<Ink> {
        super::on_paper(at)?;
        let widths = self.widths()?;
        let size = self.size()?;
        let mut ink = Ink::default();
        let titles: Vec<String> = self.columns.iter().map(|c| c.title.clone()).collect();
        // The bottom of each line of the table, the header first
        let mut lines = vec![(&titles, self.header)];
        lines.extend(self.rows.iter().map(|row| (row, self.row)));
        let mut edge = match reading {
            Reading::Down => at.y + size.y,
            Reading::Up => at.y,
        };
        for (i, (cells, height)) in lines.iter().enumerate() {
            let bottom = match reading {
                Reading::Down => edge - height,
                Reading::Up => edge,
            };
            edge = match reading {
                Reading::Down => bottom,
                Reading::Up => bottom + height,
            };
            let mut left = at.x;
            for ((column, width), text) in self.columns.iter().zip(&widths).zip(cells.iter()) {
                Rect::new(left, bottom, left + width, bottom + height).draw(&mut ink, Pen::Thin);
                let room = width - 2.0 * PAD;
                if !text.is_empty() {
                    let field = if i == 0 {
                        format!("the header \"{}\"", column.title)
                    } else {
                        format!("row {i}, column \"{}\"", column.title)
                    };
                    let used = fit::fitting(&field, text, self.letters, fit::SMALLEST.min(self.letters), room)?;
                    let (x, anchor) = match column.align {
                        Align::Left => (left + PAD, Anchor::Left),
                        Align::Middle => (left + width / 2.0, Anchor::Middle),
                        Align::Right => (left + width - PAD, Anchor::Right),
                    };
                    ink.write(Vec2::new(x, bottom + (height - used) / 2.0), used, anchor, text.clone());
                }
                left += width;
            }
        }
        Rect { low: at, high: at + size }.draw(&mut ink, Pen::Frame);
        let under = match reading {
            Reading::Down => at.y + size.y - self.header,
            Reading::Up => at.y + self.header,
        };
        ink.line(Vec2::new(at.x, under), Vec2::new(at.x + size.x, under), Pen::Frame);
        Ok(ink)
    }

    /// The header and the rows as CSV after RFC 4180: lines end with CR LF, a field with a comma, a quote or a line
    /// break stands in quotes, a quote is written twice.
    pub fn csv(&self) -> Result<String> {
        self.check()?;
        let field = |text: &String| {
            if text.contains([',', '"', '\r', '\n']) {
                format!("\"{}\"", text.replace('"', "\"\""))
            } else {
                text.clone()
            }
        };
        let titles: Vec<String> = self.columns.iter().map(|c| c.title.clone()).collect();
        let lines = std::iter::once(&titles).chain(&self.rows);
        Ok(lines.map(|row| row.iter().map(field).collect::<Vec<_>>().join(",") + "\r\n").collect())
    }
}

impl Sheet {
    /// Puts a table in a free place, as near to `near` as possible; it may lie on the frame, as tables in the corners of
    /// a sheet do. Returns its box. Refused when no place is free.
    pub fn table(&mut self, table: &Table, reading: Reading, near: Vec2) -> Result<Rect> {
        let size = table.size()?;
        let area = Rect { low: Vec2::ZERO, high: size };
        let by = free_place_near(&[area], self.space(), self.taken(), near, 0.0).ok_or_else(|| {
            Error::refused(format!(
                "no free place for a table of {} × {} mm",
                super::number(size.x),
                super::number(size.y)
            ))
        })?;
        let ink = table.ink(by, reading)?;
        self.reserve(area.moved(by))?;
        self.add(ink);
        Ok(area.moved(by))
    }
}
