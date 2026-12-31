// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How a letter is written down in the tables, and how it is read.
//!
//! A letter is a list of strokes parted by `;`, in units of which 10 make the height of a capital. A stroke is:
//! numbers, the points of a polyline; `a x y r from to`, an arc in degrees (clockwise when `to` is smaller);
//! `c x y r`, a circle; `d x y`, a dot; `g C s x y`, the letter C made `s` times as large with its origin at (x, y).

use crate::font::{latin, letters, symbols};
use geom::Segment;
use num::{Error, Result, Vec2};

/// The radius of the middle line of a dot: with the width of a stroke it is filled.
const DOT: f64 = 0.25;

/// A letter: how wide it is in units, and its strokes, with the accent that goes over or under it.
pub struct Glyph {
    /// From the left to the right edge of the centre lines, in units.
    pub width: f64,
    strokes: &'static str,
    accent: Option<latin::Accent>,
    capital: bool,
}

/// Where the next letter goes on the paper: the point (0, 0) of the letter, the way along the line, and the size of a unit.
struct Place {
    origin: Vec2,
    way: Vec2,
    unit: f64,
}

impl Place {
    fn point(&self, x: f64, y: f64) -> Vec2 {
        let up = Vec2::new(-self.way.y, self.way.x);
        self.origin + self.way * (x * self.unit) + up * (y * self.unit)
    }

    /// The same place for a letter made `s` times as large with its origin at (x, y).
    fn within(&self, s: f64, x: f64, y: f64) -> Place {
        Place { origin: self.point(x, y), way: self.way, unit: self.unit * s }
    }
}

/// The entry of a character in the tables.
fn find(c: char) -> Option<(f64, &'static str)> {
    [letters::ASCII, latin::LATIN, symbols::SYMBOLS]
        .iter()
        .flat_map(|table| table.iter())
        .find(|entry| entry.0 == c)
        .map(|entry| (entry.1, entry.2))
}

/// The letter of a character. An argument that names the character when the font has it not.
pub fn glyph(c: char) -> Result<Glyph> {
    let (c, accent) = match latin::accented(c) {
        Some((base, accent)) => (base, Some(accent)),
        None => (c, None),
    };
    let (width, strokes) = find(c).filter(|_| !c.is_control()).ok_or_else(|| {
        Error::argument(format!("the font has no letter for U+{:04X} '{}'", u32::from(c), c.escape_default()))
    })?;
    Ok(Glyph { width, strokes, accent, capital: c.is_uppercase() })
}

impl Glyph {
    /// Adds the strokes of the letter at a place: `origin` is its point (0, 0), `way` the direction of the line with
    /// length 1, `unit` the length of one unit.
    pub fn draw(&self, origin: Vec2, way: Vec2, unit: f64, out: &mut Vec<Segment>) -> Result<()> {
        let place = Place { origin, way, unit };
        draw(self.strokes, &place, 0, out)?;
        if let Some(accent) = self.accent {
            draw(&accent.strokes(self.width, self.capital), &place, 0, out)?;
        }
        Ok(())
    }
}

/// Draws the strokes of a table entry. `depth` counts the letters within letters, so that no table can run for ever.
fn draw(strokes: &str, place: &Place, depth: u8, out: &mut Vec<Segment>) -> Result<()> {
    let broken = || Error::broken(format!("a letter of the font is written wrong: {strokes}"));
    for stroke in strokes.split(';').filter(|s| !s.trim().is_empty()) {
        let mut words = stroke.split_whitespace();
        let kind = match stroke.trim_start().chars().next() {
            Some(k @ ('a' | 'c' | 'd' | 'g')) => {
                words.next();
                k
            }
            _ => 'p',
        };
        let letter = if kind == 'g' { words.next().and_then(|w| w.chars().next()) } else { None };
        let numbers: Vec<f64> = words.map(str::parse).collect::<std::result::Result<_, _>>().map_err(|_| broken())?;
        match (kind, numbers.as_slice()) {
            ('a', &[x, y, r, from, to]) => out.push(arc(place, [x, y, r], from, to)),
            ('c', &[x, y, r]) => out.push(arc(place, [x, y, r], 0.0, 360.0)),
            ('d', &[x, y]) => out.push(arc(place, [x, y, DOT], 0.0, 360.0)),
            ('g', &[s, x, y]) if depth < 3 => {
                let inner = letter.and_then(find).ok_or_else(broken)?;
                draw(inner.1, &place.within(s, x, y), depth + 1, out)?;
            }
            ('p', points) if points.len() >= 4 && points.len() % 2 == 0 => {
                let points: Vec<Vec2> = points.chunks_exact(2).map(|p| place.point(p[0], p[1])).collect();
                out.extend(points.windows(2).filter_map(|two| crate::ink::line(two[0], two[1])));
            }
            _ => return Err(broken()),
        }
    }
    Ok(())
}

fn arc(place: &Place, [x, y, r]: [f64; 3], from: f64, to: f64) -> Segment {
    let turn = place.way.y.atan2(place.way.x);
    let radians = |degrees: f64| degrees.to_radians() + turn;
    crate::ink::arc(place.point(x, y), r * place.unit, radians(from), radians(to))
}
