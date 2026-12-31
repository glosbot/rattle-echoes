// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From the words of a drawing to areas, with a font.

use super::document::{Across, Text, Up};
use crate::Error;
use num::Vec2;
use sketch::Area;
use sketch::letters::{self, Font, Level, Place, Side, Style, TextPoint, draw_in};

/// From one baseline to the next one, as a multiple of the height, by the *DXF Reference* on `MTEXT`.
const PITCH: f64 = 5.0 / 3.0;

impl Text {
    /// The words as areas in the plane of x and y, drawn with a font: a file has only the name of one. Letters that
    /// overlap each other are not joined.
    ///
    /// A text of several lines breaks them where its box ends, between words; one word that is wider runs out of it.
    ///
    /// Refused: a text that does not lie level, and what the font cannot draw.
    pub fn areas(&self, font: &impl Font) -> Result<Vec<Area>, Error> {
        let wrong = |error: num::Error| Error::new(format!("the text {:?}", self.words), error.to_string());
        let place = &self.place;
        if place.z.z.abs() < 1.0 - 1e-9 {
            return Err(Error::new(format!("the text {:?}", self.words), "it does not lie level"));
        }
        let style = Style { width: self.stretch, slant: self.lean, ..Style::default() };
        let point = TextPoint {
            at: Vec2::ZERO,
            across: match self.across {
                Across::Left => Side::Left,
                Across::Middle => Side::Middle,
                Across::Right => Side::Right,
            },
            down: if self.up == Up::Bottom { Level::Bottom } else { Level::Baseline },
            mirrored: self.mirrored[0],
            // Seen from below, up is down
            upside_down: self.mirrored[1] != (place.z.z < 0.0),
            angle: place.x.y.atan2(place.x.x),
        };
        let text = |words: &str, at: Vec2| letters::Text {
            text: words.into(),
            height: self.height,
            spacing: 0.0,
            place: Place::Point(TextPoint { at, ..point }),
        };
        // The width of the words before they are turned
        let level = |words: &str| {
            let place = Place::Point(TextPoint { mirrored: false, upside_down: false, angle: 0.0, ..point });
            let drawn = draw_in(&letters::Text { place, ..text(words, Vec2::ZERO) }, &style, font)?;
            Ok::<f64, num::Error>(drawn.bounds.map_or(0.0, |(low, high)| high.x - low.x))
        };
        let mut lines: Vec<String> = Vec::new();
        for paragraph in self.words.split('\n') {
            let Some(width) = self.box_width.filter(|&width| width > 0.0) else {
                lines.push(paragraph.into());
                continue;
            };
            let mut line = String::new();
            for word in paragraph.split(' ') {
                let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if !line.is_empty() && level(&longer).map_err(wrong)? > width {
                    lines.push(std::mem::replace(&mut line, word.into()));
                } else {
                    line = longer;
                }
            }
            lines.push(line);
        }
        let step = PITCH * self.height;
        let below = step * (lines.len() - 1) as f64;
        // The height of the first line over the insertion point
        let first = match self.up {
            Up::Baseline => 0.0,
            Up::Bottom => below,
            Up::Middle => (below - self.height) / 2.0,
            Up::Top => -self.height,
        };
        let up = if self.mirrored[1] { -place.y } else { place.y };
        let mut out: Vec<Area> = Vec::new();
        for (i, words) in lines.iter().enumerate().filter(|(_, words)| !words.trim().is_empty()) {
            let at = place.origin + up * (first - step * i as f64);
            out.extend(draw_in(&text(words, Vec2::new(at.x, at.y)), &style, font).map_err(wrong)?.areas);
        }
        let pieces = out.iter_mut().flat_map(|area| area.borders.iter_mut().flatten());
        (0..).zip(pieces).for_each(|(number, piece)| piece.0 = number);
        Ok(out)
    }
}
