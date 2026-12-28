// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One line of a text: which letters it has, and how far from its start each of them stands.

use super::bidi::{self, Base};
use super::place::{missing, unknown};
use super::shape::{Run, Set, Shaping};
use super::style::{Flow, Setting, Style};
use super::{Font, Outline, bold};
use num::{Error, Result, Vec2};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

/// A line from its start on the baseline, in the font's units, or from its top where letters stand below each other.
pub(super) struct Line {
    pub letters: Vec<Letter>,
    /// To the end of the last letter, without the spacing after it.
    pub width: f64,
}

/// A letter with the accents on it.
#[derive(Clone)]
pub(super) struct Letter {
    /// Their numbers in the font, and how far each stands from the place of the letter.
    pub parts: Vec<(u16, Vec2)>,
    pub x: f64,
    pub width: f64,
    /// The first of its characters in the paragraph.
    from: usize,
}

/// A paragraph of a text, with the levels of the characters where it runs both ways.
pub(super) struct Paragraph {
    pub text: Vec<char>,
    levels: Option<bidi::Levels>,
}

/// Sets lines with a font, in one style.
pub(super) struct Setter<'a, F: Font> {
    pub font: &'a F,
    pub style: &'a Style,
    /// Added after every letter, in the font's units.
    pub spacing: f64,
    /// Along a path Fusion's rules are others than in a box.
    pub on_path: bool,
    known: RefCell<BTreeMap<u16, Rc<Outline>>>,
}

/// A letter that is joined to the ones beside it would be torn off by a room between them.
pub(super) const JOINED: &str = "letters of a joined script cannot be moved apart; stretch the letters instead";

impl<'a, F: Font> Setter<'a, F> {
    pub fn new(font: &'a F, style: &'a Style, spacing: f64, on_path: bool) -> Result<Setter<'a, F>> {
        let fine = [style.bold, style.slant, style.width, style.pitch, style.spread].iter().all(|v| v.is_finite());
        if !fine || style.bold < 0.0 || style.slant.abs() > 1.4 || style.width <= 0.0 || style.spread < 0.0 {
            return Err(Error::refused(format!(
                "letters cannot be bolder by {}, lean by {}, be {} times as wide or follow each other at {} of their width",
                style.bold, style.slant, style.width, style.spread
            )));
        }
        if style.tab == Some(0) {
            return Err(Error::refused("tabs cannot lead to every 0 spaces"));
        }
        let spacing = spacing / 100.0 * font.measures().average_width;
        Ok(Setter { font, style, spacing, on_path, known: RefCell::default() })
    }

    pub fn fusion(&self) -> bool {
        self.style.setting == Setting::Fusion
    }

    /// Which way the letters of the font follow each other below one another: `None` when they stand side by side.
    pub fn down(&self) -> Option<Flow> {
        match self.style.setting {
            Setting::Font { flow: flow @ (Flow::Down | Flow::Up), .. } => Some(flow),
            _ => None,
        }
    }

    pub fn paragraph(&self, text: &str) -> Result<Paragraph> {
        let text: Vec<char> = text.chars().collect();
        let levels = match &self.style.setting {
            Setting::Fusion => {
                if bidi::levels(&text, Base::LeftToRight).levels.iter().any(|level| level % 2 == 1) {
                    return Err(unknown(
                        "how Fusion sets letters that are read from right to left (`Setting::Font` sets them)".into(),
                    ));
                }
                None
            }
            Setting::Font { flow: Flow::Mixed(base), .. } => Some(bidi::levels(&text, *base)),
            Setting::Font { .. } => None,
        };
        Ok(Paragraph { text, levels })
    }

    /// The outline of a letter, bold where the style says so.
    pub fn outline(&self, glyph: u16) -> Result<Rc<Outline>> {
        if let Some(outline) = self.known.borrow().get(&glyph) {
            return Ok(outline.clone());
        }
        let mut outline = self.font.outline(glyph)?;
        if self.style.bold > 0.0 {
            outline = bold::bold(&outline, self.style.bold * self.font.em())?;
        }
        let outline = Rc::new(outline);
        self.known.borrow_mut().insert(glyph, outline.clone());
        Ok(outline)
    }

    pub fn line(&self, paragraph: &Paragraph, range: Range<usize>) -> Result<Line> {
        match &self.style.setting {
            Setting::Fusion => self.by_characters(&paragraph.text[range]),
            Setting::Font { shaping, flow } => self.by_font(paragraph, range, shaping, *flow),
        }
    }

    /// After how many characters of the paragraph the letters of a stretch end.
    pub fn ends(&self, paragraph: &Paragraph, range: Range<usize>) -> Result<Vec<usize>> {
        let mut starts: Vec<usize> = self.line(paragraph, range.clone())?.letters.iter().map(|l| l.from).collect();
        if self.fusion() {
            starts.iter_mut().for_each(|from| *from += range.start);
        }
        starts.sort_unstable();
        starts.dedup();
        starts.retain(|&from| from > range.start);
        starts.push(range.end);
        Ok(starts)
    }

    /// In a box the font's pairs have a spacing of their own. Along a path they have none, and there a letter that reaches
    /// out of its width, on the left or on the right, gets as much more.
    fn by_characters(&self, text: &[char]) -> Result<Line> {
        let mut out = Line { letters: Vec::new(), width: 0.0 };
        let mut last = None;
        for (from, &character) in text.iter().enumerate() {
            let mut x = out.width;
            if let ('\t', Some(tab)) = (character, self.style.tab) {
                out.width = self.stop(out.width, tab)?;
                last = None;
                continue;
            }
            let glyph = letter(self.font, character)?;
            if from > 0 {
                let pair = match last {
                    Some(last) if !self.on_path => self.font.kerning(last, glyph),
                    _ => 0.0,
                };
                x += self.spacing + pair;
            }
            let mut width = self.width(self.font.advance(glyph)?);
            if let (true, Some((low, high))) = (self.on_path, self.outline(glyph)?.frame()) {
                width += (-low.x).max(0.0) + (high.x - width).max(0.0);
            }
            out.width = x + width;
            out.letters.push(Letter { parts: vec![(glyph, Vec2::ZERO)], x, width, from });
            last = Some(glyph);
        }
        Ok(out)
    }

    fn width(&self, advance: f64) -> f64 {
        advance * self.style.spread + self.style.bold * self.font.em()
    }

    /// Where the next letter begins behind a tab.
    fn stop(&self, x: f64, tab: u32) -> Result<f64> {
        let step = self.width(self.font.advance(letter(self.font, ' ')?)?) * f64::from(tab);
        if step > 0.0 {
            Ok(((x / step + 1e-9).floor() + 1.0) * step)
        } else {
            Err(Error::refused("tabs in a font whose space has no width"))
        }
    }

    fn by_font(&self, paragraph: &Paragraph, range: Range<usize>, shaping: &Shaping, flow: Flow) -> Result<Line> {
        let text = &paragraph.text;
        // Stretches of one direction, as they stand from left to right, and which way the whole line goes.
        let of = |range: &Range<usize>| match &paragraph.levels {
            Some(levels) => bidi::runs(&bidi::of_line(levels, text, range.clone()))
                .into_iter()
                .map(|(run, left)| (range.start + run.start..range.start + run.end, left))
                .collect(),
            None => vec![(range.clone(), flow == Flow::RightToLeft)],
        };
        let leftwards = match &paragraph.levels {
            Some(levels) => levels.base % 2 == 1,
            None => flow == Flow::RightToLeft,
        };
        // The line falls apart at its tabs. Each part begins at the next stop, seen from where the line begins.
        let mut out = Line { letters: Vec::new(), width: 0.0 };
        let mut from = range.start;
        loop {
            let tab = self
                .style
                .tab
                .and_then(|tab| Some((tab, from + text[from..range.end].iter().position(|&c| c == '\t')?)));
            let to = tab.map_or(range.end, |(_, at)| at);
            if self.spacing != 0.0 && text[from..to].iter().any(|&c| bidi::joins(c)) {
                return Err(missing(JOINED));
            }
            let mut part = Line { letters: Vec::new(), width: 0.0 };
            for (run, right_to_left) in if from < to { of(&(from..to)) } else { Vec::new() } {
                let down = matches!(flow, Flow::Down | Flow::Up);
                self.run(&mut part, &Run { text, from: run.start, to: run.end, right_to_left, down, shaping })?;
            }
            if flow == Flow::Up {
                part.letters.reverse();
                let mut y = 0.0;
                for letter in &mut part.letters {
                    letter.x = y;
                    y += letter.width + self.spacing;
                }
            }
            if leftwards {
                let step = out.width + part.width;
                out.letters.iter_mut().for_each(|letter| letter.x += step - out.width);
                out.width = step;
                part.letters.append(&mut out.letters);
                out.letters = part.letters;
            } else {
                part.letters.iter_mut().for_each(|letter| letter.x += out.width);
                out.letters.append(&mut part.letters);
                out.width += part.width;
            }
            let Some((tab, at)) = tab else { break };
            if self.down().is_some() {
                return Err(missing("tabs between letters that stand below each other"));
            }
            let stop = self.stop(out.width, tab)?;
            if leftwards {
                out.letters.iter_mut().for_each(|letter| letter.x += stop - out.width);
            }
            out.width = stop;
            from = at + 1;
        }
        Ok(out)
    }

    /// Adds a stretch of one direction to the end of a line.
    fn run(&self, line: &mut Line, run: &Run) -> Result<()> {
        let sets = self.font.shaped(run)?;
        // An accent stands behind its letter, or before it where the text runs from right to left.
        let mut groups: Vec<Vec<Set>> = Vec::new();
        for (i, set) in sets.iter().enumerate() {
            let sits = if run.right_to_left { i > 0 && sets[i - 1].sits } else { set.sits };
            match groups.last_mut() {
                Some(group) if sits => group.push(*set),
                _ => groups.push(vec![*set]),
            }
        }
        for group in groups {
            let x = if line.letters.is_empty() { line.width } else { line.width + self.spacing };
            let mut width = 0.0;
            let mut parts = Vec::new();
            for set in &group {
                let pen = if run.down { Vec2::new(0.0, -width) } else { Vec2::new(width, 0.0) };
                parts.push((set.glyph, pen + set.shift));
                width += set.advance;
            }
            let from = group.iter().map(|set| set.from).min().unwrap_or(run.from);
            let width = self.width(width);
            line.width = x + width;
            line.letters.push(Letter { parts, x, width, from });
        }
        Ok(())
    }

    /// The left and the right end of what is drawn, `None` for spaces only.
    pub fn drawn(&self, line: &Line) -> Result<Option<(f64, f64)>> {
        let mut out: Option<(f64, f64)> = None;
        for letter in &line.letters {
            for &(glyph, shift) in &letter.parts {
                let outline = self.outline(glyph)?;
                let frame = if self.fusion() && self.style.slant == 0.0 {
                    outline.frame()
                } else {
                    leaning(&outline, self.style.slant).bounds()
                };
                let Some((low, high)) = frame else { continue };
                let x = letter.x + shift.x;
                let (low, high) = (low.x + x, high.x + x);
                out = Some(out.map_or((low, high), |(a, b)| (a.min(low), b.max(high))));
            }
        }
        Ok(out)
    }
}

/// An outline that leans to the right by an angle.
pub(super) fn leaning(outline: &Outline, slant: f64) -> Outline {
    let up = Vec2::new(slant.tan(), 1.0);
    Outline { contours: outline.contours.iter().map(|c| c.moved(Vec2::ZERO, Vec2::new(1.0, 0.0), up)).collect() }
}

pub(super) fn letter(font: &impl Font, character: char) -> Result<u16> {
    font.glyph(character).ok_or(Error::refused(format!("the font has no letter for {character:?}")))
}
