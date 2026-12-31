// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! General notes and the scale bar.

use super::builder::Sheet;
use super::fit;
use super::free::free_place_near;
use super::number;
use super::rect::Rect;
use super::scale::scale_text;
use crate::ink::{Anchor, Ink, Pen};
use num::{Error, Result, Vec2};

/// The height of the letters of notes and of their heading, in millimetres.
const LETTERS: [f64; 2] = [3.5, 5.0];

/// A numbered list of notes under a heading, `width` wide, its upper left corner at (0, 0). Long notes are broken into
/// lines, a line break in a note is kept. Returns the ink and its height.
pub fn notes(heading: &str, notes: &[String], width: f64) -> Result<(Ink, f64)> {
    let [text, head] = LETTERS;
    if notes.is_empty() {
        return Err(Error::argument("no notes"));
    }
    let number_room = fit::width(&format!("{}. ", notes.len()), text)?;
    if !(width.is_finite() && width > number_room + 5.0) {
        return Err(Error::argument("notes need more width than that"));
    }
    let mut ink = Ink::default();
    let mut y = -head;
    if !heading.is_empty() {
        fit::write(&mut ink, "notes heading", Vec2::new(0.0, y), Anchor::Left, heading, head, width)?;
        y -= 2.0 * text;
    } else {
        y = -text;
    }
    for (i, note) in notes.iter().enumerate() {
        ink.write(Vec2::new(0.0, y), text, Anchor::Left, format!("{}.", i + 1));
        for line in fit::wrap("note", note, text, width - number_room)? {
            ink.write(Vec2::new(number_room, y), text, Anchor::Left, line);
            y -= 1.6 * text;
        }
        y -= 0.4 * text;
    }
    // Up to the foot of the letters of the last line, with room for the tails below them
    let height = -(y + 2.0 * text) + 0.3 * text;
    Ok((ink, height))
}

/// A scale bar for a scale: a round length of the part, at most 80 mm on paper, in black and white fields, with "0" and
/// the length in millimetres under it and the scale above. `at` is the lower left corner of its box, which is returned
/// with it.
pub fn scale_bar(scale: f64, at: Vec2) -> Result<(Ink, Rect)> {
    let text = scale_text(scale)?;
    super::on_paper(at)?;
    if !(1e-9..=1e9).contains(&scale) {
        return Err(Error::argument(format!("a scale bar for a scale from 1e-9 to 1e9, not {scale}")));
    }
    let longest = 80.0 / scale;
    let power = 10f64.powf(longest.log10().floor());
    let lead = [5.0, 2.0, 1.0].into_iter().find(|l| l * power <= longest * (1.0 + 1e-9)).unwrap_or(1.0);
    let length = lead * power;
    let fields = if lead == 2.0 { 4 } else { 5 };
    let wide = length * scale;
    let (left, bottom) = (at.x + 3.0, at.y + 5.0);
    let mut ink = Ink::default();
    let bar = Rect::new(left, bottom, left + wide, bottom + 3.0);
    bar.draw(&mut ink, Pen::Thin);
    for i in 0..fields {
        let from = left + wide * f64::from(i) / f64::from(fields);
        let to = left + wide * f64::from(i + 1) / f64::from(fields);
        if i % 2 == 0 {
            Rect::new(from, bottom, to, bottom + 3.0).fill(&mut ink);
        } else {
            ink.line(Vec2::new(from, bottom), Vec2::new(from, bottom + 3.0), Pen::Thin);
        }
    }
    ink.write(Vec2::new(left, at.y), 2.5, Anchor::Middle, "0");
    ink.write(Vec2::new(left + wide, at.y), 2.5, Anchor::Middle, format!("{} mm", number(length)));
    ink.write(Vec2::new(left + wide / 2.0, bottom + 5.0), 3.5, Anchor::Middle, format!("SCALE {text}"));
    let end = left + wide + fit::width(&format!("{} mm", number(length)), 2.5)? / 2.0;
    Ok((ink, Rect::new(at.x, at.y, end.max(left + wide + 3.0), bottom + 8.5)))
}

impl Sheet {
    /// Puts notes in a free place, as near to the upper left corner as possible. Returns their box.
    pub fn notes(&mut self, heading: &str, list: &[String], width: f64) -> Result<Rect> {
        let (ink, height) = notes(heading, list, width)?;
        let area = Rect::new(0.0, -height, width, 0.0);
        let corner = Vec2::new(self.space().low.x, self.space().high.y);
        let by = free_place_near(&[area], self.space(), self.taken(), corner, super::free::CLEAR)
            .ok_or_else(|| Error::refused("no free place for the notes"))?;
        let ink = ink.placed(1.0, 0.0, by)?;
        self.reserve(area.moved(by))?;
        self.add(ink);
        Ok(area.moved(by))
    }
}
