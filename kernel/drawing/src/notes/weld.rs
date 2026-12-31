// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Weld signs after ISO 2553, system A: the sign of the arrow side on the reference line, that of the other side on the
//! dashed line below it.

use super::arrow::head;
use super::{Head, Style, TINY, places};
use crate::font::width;
use crate::ink::{Anchor, Ink, Pen, arc};
use num::{Error, Result, Vec2};
use std::f64::consts::{PI, TAU};

/// The kinds of seams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeldKind {
    /// A triangle in the corner of two sheets.
    Fillet,
    /// A butt weld between square edges.
    Square,
    /// A butt weld between two bevelled edges.
    V,
    /// A butt weld with one bevelled edge.
    Bevel,
    /// A butt weld with a rounded groove.
    U,
    /// A spot weld.
    Spot,
    /// A hole or slot filled with weld.
    Plug,
    /// A seam weld by resistance.
    Seam,
}

/// The seam on one side of the joint.
#[derive(Clone, Debug, PartialEq)]
pub struct Bead {
    /// Its kind.
    pub kind: WeldKind,
    /// The size across, written before the sign: "a5", "z7", "s4" or a diameter.
    pub size: String,
    /// The length, written after the sign: "50" or "3 x 50 (100)".
    pub length: String,
}

/// What a weld sign says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weld {
    /// The seam on the side to which the arrow points.
    pub arrow: Option<Bead>,
    /// The seam on the other side of the joint.
    pub other: Option<Bead>,
    /// Around the whole joint: a circle at the bend of the leader.
    pub all_around: bool,
    /// Welded on site: a flag.
    pub field: bool,
    /// The process or other words, in a fork at the end of the line.
    pub tail: String,
}

/// The height of the signs, in letter heights.
const TALL: f64 = 1.2;

/// The width of a sign.
fn wide(kind: WeldKind, tall: f64) -> f64 {
    match kind {
        WeldKind::Fillet | WeldKind::Bevel | WeldKind::Spot => tall,
        WeldKind::Square => tall * 0.4,
        WeldKind::V => 2.0 * tall / 3f64.sqrt(),
        WeldKind::U => tall * 0.7,
        WeldKind::Plug => tall * 1.4,
        WeldKind::Seam => tall * 1.3,
    }
}

/// The sign from `x` on the line at `y`, standing above it for `side` 1 and hanging below for -1.
fn sign(kind: WeldKind, x: f64, y: f64, side: f64, tall: f64) -> Ink {
    let at = |dx: f64, dy: f64| Vec2::new(x + dx, y + side * dy);
    let mut ink = Ink::default();
    let t = tall;
    match kind {
        WeldKind::Fillet => ink.path(&[at(0.0, 0.0), at(0.0, t), at(t, 0.0)], Pen::Thin),
        WeldKind::Square => {
            for dx in [0.0, 0.4 * t] {
                ink.line(at(dx, 0.0), at(dx, t), Pen::Thin);
            }
        }
        WeldKind::V => {
            let half = t / 3f64.sqrt();
            ink.path(&[at(0.0, t), at(half, 0.0), at(2.0 * half, t)], Pen::Thin);
        }
        WeldKind::Bevel => {
            ink.line(at(0.0, 0.0), at(0.0, t), Pen::Thin);
            ink.line(at(0.0, 0.0), at(t, t), Pen::Thin);
        }
        WeldKind::U => {
            let r = 0.35 * t;
            let foot = 0.3 * t;
            ink.line(at(r, 0.0), at(r, foot), Pen::Thin);
            ink.line(at(0.0, t), at(0.0, foot + r), Pen::Thin);
            ink.line(at(2.0 * r, t), at(2.0 * r, foot + r), Pen::Thin);
            ink.draw(arc(at(r, foot + r), r, side * PI, side * TAU), Pen::Thin);
        }
        WeldKind::Spot => ink.circle(at(t / 2.0, t / 2.0), t / 2.0, Pen::Thin),
        WeldKind::Plug => {
            let (w, h) = (1.4 * t, 0.7 * t);
            ink.path(&[at(0.0, 0.0), at(0.0, h), at(w, h), at(w, 0.0), at(0.0, 0.0)], Pen::Thin);
        }
        WeldKind::Seam => {
            let r = t / 2.0;
            ink.circle(at(0.65 * t, r), r, Pen::Thin);
            for dy in [r - 0.18 * t, r + 0.18 * t] {
                ink.line(at(0.0, dy), at(1.3 * t, dy), Pen::Thin);
            }
        }
    }
    ink
}

/// The width of a seam with its words.
fn seam_width(seam: &Bead, style: &Style) -> Result<f64> {
    let h = style.height;
    let room = |text: &str| if text.is_empty() { Ok(0.0) } else { width(text, h).map(|w| w + 1.0) };
    Ok(room(&seam.size)? + wide(seam.kind, TALL * h) + room(&seam.length)?)
}

/// A weld sign: an arrow to the joint at `tip`, a line to `elbow`, and there the reference line, to the side away from
/// the tip.
pub fn weld_sign(tip: Vec2, elbow: Vec2, weld: &Weld, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[tip, elbow])?;
    let way = (tip - elbow).unit().filter(|_| (tip - elbow).length() >= TINY);
    let way = way.ok_or_else(|| Error::argument("a leader needs a tip and an elbow apart from it"))?;
    if weld.arrow.is_none() && weld.other.is_none() {
        return Err(Error::argument("a weld sign needs a seam on one side"));
    }
    let h = style.height;
    let tall = TALL * h;
    let mut widest = 0.0f64;
    for seam in weld.arrow.iter().chain(&weld.other) {
        widest = widest.max(seam_width(seam, style)?);
    }
    width(&weld.tail, h)?;
    // Room for the circle and the flag at the bend
    let margin = if weld.field { 1.6 * h } else { h };
    let length = margin + widest + h;
    let side = if elbow.x >= tip.x { 1.0 } else { -1.0 };
    let left = if side > 0.0 { elbow.x } else { elbow.x - length };
    let start = left + if side > 0.0 { margin } else { h };
    let mut ink = head(tip, way, &Style { head: Head::Filled, ..*style });
    ink.line(tip, elbow, Pen::Thin);
    ink.line(elbow, elbow + Vec2::new(side * length, 0.0), Pen::Thin);
    // The dashed line says which side is which; a symmetrical joint needs none
    let symmetric = weld.arrow == weld.other;
    let lower = elbow.y - if symmetric { 0.0 } else { 1.2 };
    if !symmetric {
        ink.line(Vec2::new(left, lower), Vec2::new(left + length, lower), Pen::Hidden);
    }
    for (seam, way, base) in [(&weld.arrow, 1.0, elbow.y), (&weld.other, -1.0, lower)] {
        let Some(seam) = seam else { continue };
        let text = base + way * tall / 2.0 - h / 2.0;
        let mut x = start;
        if !seam.size.is_empty() {
            ink.write(Vec2::new(x, text), h, Anchor::Left, seam.size.as_str());
            x += width(&seam.size, h)? + 1.0;
        }
        ink.add(sign(seam.kind, x, base, way, tall));
        x += wide(seam.kind, tall) + 1.0;
        if !seam.length.is_empty() {
            ink.write(Vec2::new(x, text), h, Anchor::Left, seam.length.as_str());
        }
    }
    if weld.all_around {
        ink.circle(elbow, 0.35 * h, Pen::Thin);
    }
    if weld.field {
        let top = elbow + Vec2::new(0.0, 2.6 * h);
        ink.line(elbow, top, Pen::Thin);
        let point = top + Vec2::new(side * h, -0.3 * h);
        let low = top - Vec2::new(0.0, 0.6 * h);
        let corners = if side > 0.0 { [top, low, point] } else { [top, point, low] };
        ink.fill(&corners);
    }
    if !weld.tail.is_empty() {
        let end = elbow + Vec2::new(side * length, 0.0);
        for dy in [-1.0, 1.0] {
            ink.line(end, end + Vec2::new(side * 0.8 * h, dy * 0.8 * h), Pen::Thin);
        }
        let anchor = if side > 0.0 { Anchor::Left } else { Anchor::Right };
        ink.write(end + Vec2::new(side * h, -h / 2.0), h, anchor, weld.tail.as_str());
    }
    Ok(ink)
}
