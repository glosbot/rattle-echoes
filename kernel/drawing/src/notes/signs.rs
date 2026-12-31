// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Tolerances of form and place in frames (ISO 1101), datums and datum targets (ISO 5459) and the state of edges
//! (ISO 13715).

use super::arrow::{angle_of, head, left, unit};
use super::block::Block;
use super::leader::shelf;
use super::{Head, Style, TINY, number, places};
use crate::font::width;
use crate::ink::{Anchor, Ink, Pen};
use num::{Error, Result, Vec2};

/// What a tolerance frame controls (ISO 1101).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// ⏤
    Straightness,
    /// ⏥
    Flatness,
    /// ○
    Roundness,
    /// ⌭
    Cylindricity,
    /// ⌒
    LineProfile,
    /// ⌓
    SurfaceProfile,
    /// ⫽
    Parallelism,
    /// ⟂
    Perpendicularity,
    /// ∠
    Angularity,
    /// ⌖
    Position,
    /// ◎, also concentricity.
    Coaxiality,
    /// ⌯
    Symmetry,
    /// ↗
    Runout,
    /// ⌰
    TotalRunout,
}

impl Control {
    /// Its sign.
    pub fn sign(self) -> &'static str {
        match self {
            Control::Straightness => "⏤",
            Control::Flatness => "⏥",
            Control::Roundness => "○",
            Control::Cylindricity => "⌭",
            Control::LineProfile => "⌒",
            Control::SurfaceProfile => "⌓",
            Control::Parallelism => "⫽",
            Control::Perpendicularity => "⟂",
            Control::Angularity => "∠",
            Control::Position => "⌖",
            Control::Coaxiality => "◎",
            Control::Symmetry => "⌯",
            Control::Runout => "↗",
            Control::TotalRunout => "⌰",
        }
    }

    /// Whether it may stand with datums (the form tolerances may not) and whether it has to.
    fn datums(self) -> (bool, bool) {
        use Control::*;
        match self {
            Straightness | Flatness | Roundness | Cylindricity => (false, false),
            LineProfile | SurfaceProfile | Position => (true, false),
            _ => (true, true),
        }
    }
}

/// What one tolerance frame says.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    /// The kind of tolerance.
    pub control: Control,
    /// The width of the zone, a size of the part, above 0.
    pub value: f64,
    /// "⌀" before the value: the zone is a cylinder or a circle. "S⌀" with `ball`.
    pub diameter: bool,
    /// "S" before "⌀": the zone is a ball.
    pub ball: bool,
    /// Modifiers after the value: Ⓜ, Ⓛ, Ⓟ, Ⓔ, Ⓕ.
    pub modifiers: String,
    /// Up to three datums, each a letter or two joined as "A-B", with a modifier if wanted.
    pub datums: Vec<String>,
}

impl Feature {
    /// A tolerance of a width, without zone sign, modifiers and datums.
    pub fn new(control: Control, value: f64) -> Feature {
        Feature { control, value, diameter: false, ball: false, modifiers: String::new(), datums: Vec::new() }
    }

    /// The words of the compartments.
    fn cells(&self, style: &Style) -> Result<Vec<String>> {
        if !(self.value > 0.0 && self.value < 1e9) {
            return Err(Error::argument("a tolerance of form or place is above 0"));
        }
        let (may, has_to) = self.control.datums();
        if !may && !self.datums.is_empty() {
            return Err(Error::argument("a tolerance of form takes no datum"));
        }
        if has_to && self.datums.is_empty() {
            return Err(Error::argument("this tolerance needs a datum"));
        }
        if self.datums.len() > 3 {
            return Err(Error::argument("a frame holds at most three datums"));
        }
        if !self.modifiers.chars().all(|c| "ⓂⓁⓅⒺⒻ".contains(c)) {
            return Err(Error::argument("the modifiers are Ⓜ, Ⓛ, Ⓟ, Ⓔ and Ⓕ"));
        }
        if self.ball && !self.diameter {
            return Err(Error::argument("a ball zone is written with a diameter"));
        }
        for datum in &self.datums {
            letters(datum.trim_end_matches(['Ⓜ', 'Ⓛ']))?;
        }
        let zone = match (self.diameter, self.ball) {
            (true, true) => "S⌀",
            (true, false) => "⌀",
            _ => "",
        };
        let value = format!("{zone}{}{}", number(self.value, style.decimals.max(4), style.comma), self.modifiers);
        Ok([self.control.sign().to_string(), value].into_iter().chain(self.datums.iter().cloned()).collect())
    }
}

/// Refuses what is no datum letter: capital letters, without I, O and Q, one or two, or two datums joined by "-".
fn letters(datum: &str) -> Result<()> {
    let good = |part: &str| {
        (1..=2).contains(&part.len()) && part.chars().all(|c| c.is_ascii_uppercase() && !"IOQ".contains(c))
    };
    if datum.split('-').all(good) {
        Ok(())
    } else {
        Err(Error::argument(format!("\"{datum}\" is no datum: capital letters other than I, O and Q")))
    }
}

/// The frame with its lower left corner at the origin, and its width.
fn frame(feature: &Feature, style: &Style) -> Result<(Ink, f64)> {
    let h = style.height;
    let mut ink = Ink::default();
    let mut x = 0.0;
    for text in feature.cells(style)? {
        let wide = (width(&text, h)? + h).max(2.0 * h);
        ink.write(Vec2::new(x + wide / 2.0, h / 2.0), h, Anchor::Middle, text);
        x += wide;
        ink.line(Vec2::new(x, 0.0), Vec2::new(x, 2.0 * h), Pen::Thin);
    }
    for y in [0.0, 2.0 * h] {
        ink.line(Vec2::new(0.0, y), Vec2::new(x, y), Pen::Thin);
    }
    ink.line(Vec2::new(0.0, 0.0), Vec2::new(0.0, 2.0 * h), Pen::Thin);
    Ok((ink, x))
}

/// A tolerance frame with its lower left corner at `at`.
pub fn tolerance_frame(at: Vec2, feature: &Feature, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[at])?;
    frame(feature, style)?.0.placed(1.0, 0.0, at)
}

/// A tolerance frame at `at` with a leader and arrow to `tip`: straight up or down where the tip lies under or over the
/// frame, else from the middle of the nearer end with one bend.
pub fn tolerance_leader(tip: Vec2, at: Vec2, feature: &Feature, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[tip, at])?;
    let (frame, width) = frame(feature, style)?;
    let h = style.height;
    let mut ink = frame.placed(1.0, 0.0, at)?;
    let path = if tip.x >= at.x && tip.x <= at.x + width {
        let edge = if tip.y < at.y { at.y } else { at.y + 2.0 * h };
        if (tip.y - at.y - h).abs() <= h + TINY {
            return Err(Error::argument("the tip of a leader lies outside of its frame"));
        }
        vec![Vec2::new(tip.x, edge), tip]
    } else {
        let (side, sign) = if tip.x < at.x { (at.x, -1.0) } else { (at.x + width, 1.0) };
        let start = Vec2::new(side, at.y + h);
        let bend = Vec2::new(side + sign * style.arrow.min((tip.x - side).abs() / 2.0), at.y + h);
        vec![start, bend, tip]
    };
    ink.path(&path, Pen::Thin);
    let last = path[path.len() - 2];
    let way = (tip - last).unit().ok_or_else(|| Error::argument("a leader of no length"))?;
    ink.add(head(tip, way, &Style { head: Head::Filled, ..*style }));
    Ok(ink)
}

/// A datum (ISO 5459): a filled triangle with its base on the line at `on`, a line to a square box with the letter at
/// the distance `reach` along `outward`, which points out of the material.
pub fn datum(on: Vec2, outward: Vec2, letter: &str, reach: f64, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[on, outward])?;
    letters(letter)?;
    let out = outward.unit().ok_or_else(|| Error::argument("a datum needs a way out of the material"))?;
    let h = style.height;
    let side = h * 1.15;
    let tall = side * 3f64.sqrt() / 2.0;
    let half = h.max((width(letter, h)? + 1.5) / 2.0);
    // Along the line, from the middle of the box to its border
    let border = (half / out.x.abs()).min(h / out.y.abs());
    if !(reach >= tall + border + 0.5 && reach < 1e9) {
        return Err(Error::argument("the box of a datum stands clear of its triangle"));
    }
    let along = left(out) * (side / 2.0);
    let mut ink = Ink::default();
    // Counter-clockwise for every side: `along` is to the left of `out`
    ink.fill(&[on - along, on + out * tall, on + along]);
    let middle = on + out * reach;
    ink.line(on + out * tall, middle - out * border, Pen::Thin);
    let corner = |x: f64, y: f64| middle + Vec2::new(x * half, y * h);
    ink.path(
        &[corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0), corner(-1.0, -1.0)],
        Pen::Thin,
    );
    ink.write(middle - Vec2::new(0.0, h / 2.0), h, Anchor::Middle, letter);
    Ok(ink)
}

/// A datum target (ISO 5459): a cross at the place `point` of the part, a leader to a circle at `at` that is halved,
/// with the name of the target (such as A1) below and the size of the target area above, if it has one.
pub fn datum_target(point: Vec2, at: Vec2, name: &str, area: Option<&str>, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[point, at])?;
    let digits = name.find(|c: char| c.is_ascii_digit()).unwrap_or(name.len());
    let (letter, number) = name.split_at(digits);
    letters(letter)?;
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return Err(Error::argument("a datum target is named by its datum and a number, as A1"));
    }
    let h = style.height;
    let area_width = area.map_or(Ok(0.0), |a| width(a, h))?;
    let radius = (1.6 * h).max(width(name, h)? / 2.0 + 1.5).max(area_width / 2.0 + 1.5);
    let way = (point - at).unit().filter(|_| (point - at).length() > radius + h);
    let way = way.ok_or_else(|| Error::argument("the circle of a datum target stands clear of its point"))?;
    let mut ink = Ink::default();
    ink.circle(at, radius, Pen::Thin);
    ink.line(at - Vec2::new(radius, 0.0), at + Vec2::new(radius, 0.0), Pen::Thin);
    ink.write(at - Vec2::new(0.0, h + 0.5), h, Anchor::Middle, name);
    if let Some(area) = area {
        ink.write(at + Vec2::new(0.0, 0.6), h, Anchor::Middle, area);
    }
    ink.line(at + way * radius, point, Pen::Thin);
    for angle in [0.25, 0.75] {
        let arm = unit(angle_of(way) + angle * std::f64::consts::PI) * (h / 2.0);
        ink.line(point - arm, point + arm, Pen::Visible);
    }
    Ok(ink)
}

/// The state of an edge (ISO 13715): a leader to the edge and on its shelf the corner sign with the size. A size above 0
/// is a burr or passing that is allowed, below 0 an undercut; with two, the upper and the lower limit.
pub fn edge_sign(tip: Vec2, elbow: Vec2, sizes: &[f64], style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[tip, elbow])?;
    if !(1..=2).contains(&sizes.len()) || sizes.iter().any(|v| !(v.abs() < 1e9)) || sizes.iter().all(|&v| v == 0.0) {
        return Err(Error::argument("an edge has one or two sizes, not all 0"));
    }
    let h = style.height;
    let text = |v: f64| {
        let text = number(v, style.decimals, style.comma);
        if v > 0.0 { format!("+{text}") } else { text }
    };
    let mut block = Block::default();
    // The corner of the sign: an upright and a level stroke
    let tall = if sizes.len() > 1 { 2.2 * h } else { 1.4 * h };
    block.ink.path(&[Vec2::new(0.5, 0.0), Vec2::new(0.5, tall), Vec2::new(0.5 + h, tall)], Pen::Thin);
    block.width = 1.0;
    block.top = tall;
    let mut sorted = sizes.to_vec();
    sorted.sort_by(|a, b| b.total_cmp(a));
    let begin = block.width + 0.5;
    let mut widest = 0.0f64;
    for (i, &v) in sorted.iter().enumerate() {
        let y = if sorted.len() > 1 && i == 0 { h + 0.6 } else { 0.0 };
        let text = text(v);
        widest = widest.max(width(&text, h)?);
        block.ink.write(Vec2::new(begin, y), h, Anchor::Left, text);
    }
    block.width = (begin + widest).max(1.5 + h);
    if (tip - elbow).length() < TINY {
        return Err(Error::argument("a leader needs a tip and an elbow apart from it"));
    }
    shelf(tip, elbow, &[block], style.head, style)
}
