// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Leaders with a shelf, and words that stand alone.

use super::arrow::head;
use super::block::Block;
use super::{Head, Style, TINY, places};
use crate::ink::{Anchor, Ink, Pen};
use num::{Error, Result, Vec2};

/// How far a line of words stands below the one before it, in letter heights.
pub(super) const LINE: f64 = 1.6;

/// The lines of words as blocks.
pub(super) fn blocks(lines: &[&str], style: &Style) -> Result<Vec<Block>> {
    let block = |text: &&str| {
        let mut block = Block::default();
        block.text(text, style.height, 0.0)?;
        Ok(block)
    };
    lines.iter().map(block).collect()
}

/// A line with a head at `tip`, a shelf from `elbow` to the side away from the tip, the first block on the shelf and
/// the others below it.
pub(super) fn shelf(tip: Vec2, elbow: Vec2, blocks: &[Block], end: Head, style: &Style) -> Result<Ink> {
    let Some(way) = (tip - elbow).unit() else {
        return Err(Error::argument("a leader needs a tip and an elbow apart from it"));
    };
    let side = if elbow.x >= tip.x { 1.0 } else { -1.0 };
    let length = blocks.iter().map(|b| b.width).fold(0.0, f64::max) + 2.0;
    let mut ink = head(tip, way, &Style { head: end, ..*style });
    ink.line(tip, elbow, Pen::Thin);
    ink.line(elbow, elbow + Vec2::new(side * length, 0.0), Pen::Thin);
    let mut below = elbow.y - style.text_gap;
    for (i, block) in blocks.iter().enumerate() {
        let y = if i == 0 {
            elbow.y + style.text_gap - block.bottom
        } else {
            below -= block.top;
            let y = below;
            below += block.bottom - style.height * (LINE - 1.0);
            y
        };
        let left = if side > 0.0 { elbow.x + 1.0 } else { elbow.x - 1.0 - block.width };
        ink.add(block.ink.placed(1.0, 0.0, Vec2::new(left, y))?);
    }
    Ok(ink)
}

/// A leader from a place of the part: an arrow or a dot at `tip`, a line to `elbow`, and there a shelf with the first
/// line of words on it and the others below.
pub fn leader(tip: Vec2, elbow: Vec2, lines: &[&str], end: Head, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[tip, elbow])?;
    if lines.iter().all(|line| line.is_empty()) {
        return Err(Error::argument("a leader needs words"));
    }
    if (tip - elbow).length() < TINY {
        return Err(Error::argument("a leader needs a tip and an elbow apart from it"));
    }
    shelf(tip, elbow, &blocks(lines, style)?, end, style)
}

/// Lines of words below each other; `at` is where the first letter of the first line stands.
pub fn note(at: Vec2, lines: &[&str], style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[at])?;
    if lines.iter().all(|line| line.trim().is_empty()) {
        return Err(Error::argument("a note needs words"));
    }
    let mut ink = Ink::default();
    for (i, line) in lines.iter().enumerate() {
        if !line.is_empty() {
            let down = style.height * LINE * i as f64;
            // Refuses a sign that the letters do not have
            crate::font::width(line, style.height)?;
            ink.write(Vec2::new(at.x, at.y - down), style.height, Anchor::Left, *line);
        }
    }
    Ok(ink)
}
