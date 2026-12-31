// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Notes of holes (ISO 15786) and of bends in sheet metal.

use super::block::{Block, words};
use super::leader::{blocks, shelf};
use super::{Label, Style, Tolerance, number, places};
use crate::ink::Ink;
use feature::hole::{DRILL_TIP, Depth, Hole, Mouth, for_thread};
use num::{Error, Result, Vec2};

/// The thread of a tapped hole.
#[derive(Clone, Debug, PartialEq)]
pub struct Screwed {
    /// As it is written on a drawing: as in M8 or M8x1.
    pub name: String,
    /// How far the thread is of use, in millimetres; `None` through.
    pub length: Option<f64>,
}

/// What a note says of a hole: how many there are, its shape, and the thread cut into it.
#[derive(Clone, Debug, PartialEq)]
pub struct HoleNote {
    /// How many holes are alike.
    pub count: u32,
    /// The shape, sizes of the part.
    pub hole: Hole,
    /// The tolerance of its diameter.
    pub tolerance: Tolerance,
    /// The thread, when it is tapped. The hole is then the one that is drilled.
    pub thread: Option<Screwed>,
}

impl HoleNote {
    /// A note of `count` holes of one shape.
    pub fn new(hole: Hole, count: u32) -> HoleNote {
        HoleNote { count, hole, tolerance: Tolerance::None, thread: None }
    }

    /// A note of tapped holes, with the drill of the tables of `feature::hole`. Refused for a thread that they lack.
    pub fn tapped(name: &str, length: Option<f64>, count: u32) -> Result<HoleNote> {
        let thread = Some(Screwed { name: name.to_string(), length });
        Ok(HoleNote { thread, ..HoleNote::new(for_thread(name, length)?, count) })
    }

    /// The lines of the note.
    fn lines(&self, style: &Style) -> Result<Vec<Block>> {
        let hole = &self.hole;
        let size = |v: f64| {
            if v > 0.0 && v.is_finite() {
                Ok(number(v, style.decimals, style.comma))
            } else {
                Err(Error::argument("the sizes of a hole are above 0"))
            }
        };
        let deep = |depth: Depth| -> Result<String> {
            Ok(match depth {
                Depth::Shoulder(d) => format!("↧ {}", size(d)?),
                Depth::Tip(d) => format!("↧ {} TO POINT", size(d)?),
                Depth::Through => "THRU".to_string(),
                Depth::Next => "THRU NEXT".to_string(),
                Depth::Face(_) => "UP TO FACE".to_string(),
            })
        };
        let count = if self.count > 1 { format!("{}x ", self.count) } else { String::new() };
        let drill = size(hole.diameter)?;
        let mut extra = deep(hole.depth)?;
        if matches!(hole.depth, Depth::Shoulder(_) | Depth::Tip(_)) {
            match hole.tip {
                None => extra.push_str(" FLAT"),
                Some(tip) if (tip - DRILL_TIP).abs() > 1e-9 => {
                    extra = format!("{extra} POINT {}°", size(tip.to_degrees())?);
                }
                Some(_) => {}
            }
        }
        if hole.taper != 0.0 {
            // How many millimetres of depth take one from the diameter
            extra = format!("{extra} TAPER 1:{}", size(0.5 / hole.taper.tan())?);
        }
        let mut plain: Vec<String> = Vec::new();
        let first = match &self.thread {
            Some(thread) => {
                if thread.name.is_empty() {
                    return Err(Error::argument("a thread needs a name"));
                }
                let length = match thread.length {
                    None => "THRU".to_string(),
                    Some(length) => format!("↧ {}", size(length)?),
                };
                plain.push(format!("⌀{drill} {extra}"));
                let mut block = Block::default();
                block.text(&format!("{count}{} {length}", thread.name), style.height, 0.0)?;
                block
            }
            None => {
                let label = Label {
                    count: self.count,
                    suffix: format!(" {extra}"),
                    tolerance: self.tolerance.clone(),
                    ..Label::default()
                };
                words("⌀", hole.diameter, "", &label, style)?
            }
        };
        let wider = |v: f64| {
            if v > hole.diameter { size(v) } else { Err(Error::argument("the mouth of a hole is wider than the hole")) }
        };
        match hole.mouth {
            Mouth::Plain => {}
            Mouth::Bore { diameter, depth } => plain.push(format!("⌴ ⌀{} ↧ {}", wider(diameter)?, size(depth)?)),
            Mouth::Sink { diameter, angle, recess } => {
                let diameter = wider(diameter)?;
                if recess > 0.0 {
                    plain.push(format!("⌴ ⌀{diameter} ↧ {}", size(recess)?));
                }
                plain.push(format!("⌵ ⌀{diameter} x {}°", size(angle.to_degrees())?));
            }
        }
        let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
        Ok(std::iter::once(first).chain(blocks(&plain, style)?).collect())
    }
}

/// The note of a hole with a leader whose arrow is at `tip`.
pub fn hole_note(tip: Vec2, elbow: Vec2, note: &HoleNote, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[tip, elbow])?;
    shelf(tip, elbow, &note.lines(style)?, style.head, style)
}

/// A bend of a flat pattern of sheet metal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    /// Towards the viewer of the flat pattern.
    pub up: bool,
    /// By how much the sheet is turned, in radians, above 0 and at most a half turn.
    pub angle: f64,
    /// The inner radius, a size of the part.
    pub radius: f64,
}

/// The note of a bend, "UP 90° R 1.5", with a leader whose arrow is on the bend line.
pub fn bend_note(tip: Vec2, elbow: Vec2, bend: &Bend, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[tip, elbow])?;
    if !(bend.angle > 0.0 && bend.angle <= std::f64::consts::PI + 1e-9 && bend.radius >= 0.0 && bend.radius < 1e9) {
        return Err(Error::argument("a bend turns by up to a half turn around a radius that is not below 0"));
    }
    let way = if bend.up { "UP" } else { "DOWN" };
    let degrees = number(bend.angle.to_degrees(), style.decimals, style.comma);
    let radius = number(bend.radius, style.decimals, style.comma);
    let text = format!("{way} {degrees}° R {radius}");
    shelf(tip, elbow, &blocks(&[&text], style)?, style.head, style)
}
