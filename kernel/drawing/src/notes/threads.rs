// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The signs of screw threads (ISO 6410-1): crests as wide lines, the bottom of the grooves as thin ones.

use super::arrow::{left, unit};
use super::{Style, places};
use crate::ink::{Ink, Pen, arc};
use feature::thread::{Side, find};
use num::{Error, Result, Vec2};

/// The sizes of a thread that its sign shows, all of the part in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadSign {
    /// The larger diameter.
    pub major: f64,
    /// The smaller one.
    pub minor: f64,
    /// The length of the whole thread.
    pub length: f64,
    /// Whether the run-out after the whole thread is shown, at 30 degrees to the axis.
    pub run_out: bool,
    /// How deep the drilled hole of a thread inside is, when it ends in the material; its point has 118 degrees.
    pub hole_depth: Option<f64>,
}

/// From which side a thread is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadView {
    /// A thread on a bolt, seen from outside.
    External,
    /// A thread in a hole, cut open by a section.
    Internal,
    /// A thread in a hole that is not cut: all dashed.
    Hidden,
}

impl ThreadSign {
    /// The diameters of the thread of this name ("M10", "M8x1", "G 1/2") in the tables of `feature::thread`, for the
    /// bolt (`inside` false) or the nut.
    pub fn of(name: &str, inside: bool, length: f64) -> Result<ThreadSign> {
        let size = find(name)?;
        let shape = size.shape(if inside { Side::Inside } else { Side::Outside })?;
        Ok(ThreadSign { major: shape.major, minor: shape.minor, length, run_out: false, hole_depth: None })
    }

    fn check(&self) -> Result<()> {
        if !(self.minor > 0.0 && self.minor < self.major && self.major < 1e9 && self.length > 0.0 && self.length < 1e9)
        {
            return Err(Error::argument("a thread has a length and two diameters above 0, the minor one smaller"));
        }
        if self.hole_depth.is_some_and(|depth| !(depth >= self.length && depth < 1e9)) {
            return Err(Error::argument("the drilled hole of a thread is at least as deep as the thread"));
        }
        Ok(())
    }
}

/// A thread seen along its axis: a whole wide circle at the crests and three quarters of a thin circle at the bottom of
/// the grooves, open at the upper right.
pub fn thread_end(centre: Vec2, sign: &ThreadSign, view: ThreadView, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[centre])?;
    sign.check()?;
    let (major, minor) = (sign.major / 2.0 * style.scale, sign.minor / 2.0 * style.scale);
    let (crest, ground, whole, thin) = match view {
        ThreadView::External => (major, minor, Pen::Visible, Pen::Thin),
        ThreadView::Internal => (minor, major, Pen::Visible, Pen::Thin),
        ThreadView::Hidden => (minor, major, Pen::Hidden, Pen::Hidden),
    };
    let mut ink = Ink::default();
    ink.circle(centre, crest, whole);
    ink.draw(arc(centre, ground, 80f64.to_radians(), 350f64.to_radians()), thin);
    Ok(ink)
}

/// A thread seen from its side. `start` is the middle of the free end of the bolt or of the mouth of the hole, `angle`
/// the way from there along the axis into the thread, in radians. A centre line is drawn along the axis.
pub fn thread_side(start: Vec2, angle: f64, sign: &ThreadSign, view: ThreadView, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[start])?;
    sign.check()?;
    if !angle.is_finite() {
        return Err(Error::argument("the axis of a thread is an angle"));
    }
    let along = unit(angle);
    let across = left(along);
    let scale = style.scale;
    let at = |x: f64, r: f64| start + along * (x * scale) + across * (r * scale);
    let (major, minor) = (sign.major / 2.0, sign.minor / 2.0);
    let length = sign.length;
    // The run-out falls at 30 degrees to the axis
    let run = if sign.run_out { (major - minor) * 3f64.sqrt() } else { 0.0 };
    let (whole, thin) = match view {
        ThreadView::Hidden => (Pen::Hidden, Pen::Hidden),
        _ => (Pen::Visible, Pen::Thin),
    };
    let outside = view == ThreadView::External;
    let (crest, ground) = if outside { (major, minor) } else { (minor, major) };
    let depth = if outside { length + run } else { sign.hole_depth.unwrap_or(length).max(length + run) };
    let mut ink = Ink::default();
    for side in [-1.0, 1.0] {
        ink.line(at(0.0, side * crest), at(depth, side * crest), whole);
        ink.line(at(0.0, side * ground), at(length, side * ground), thin);
        if sign.run_out {
            // From the end of the whole thread to the cylinder of the other diameter
            ink.line(at(length, side * ground), at(length + run, side * crest), thin);
        }
    }
    ink.line(at(length, -major), at(length, major), whole);
    if outside {
        ink.line(at(0.0, -major), at(0.0, major), whole);
    } else if sign.hole_depth.is_some() {
        let tip = minor / (59f64.to_radians()).tan();
        ink.line(at(depth, -minor), at(depth, minor), whole);
        for side in [-1.0, 1.0] {
            ink.line(at(depth, side * minor), at(depth + tip, 0.0), whole);
        }
    }
    let end = if !outside && sign.hole_depth.is_some() { depth + minor / (59f64.to_radians()).tan() } else { depth };
    ink.line(at(0.0, 0.0) - along * 3.0, at(end, 0.0) + along * 3.0, Pen::Centre);
    Ok(ink)
}
