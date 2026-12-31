// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The signs of surface texture (ISO 1302, ISO 21920-1).

use super::arrow::{angle_of, head, turn, unit};
use super::{Head, Style, TINY, places};
use crate::font::width;
use crate::ink::{Anchor, Ink, Pen};
use num::{Error, Result, Vec2};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// What may be done to the surface to make it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Removal {
    /// Any process: the open sign.
    #[default]
    Any,
    /// Material has to be taken off: the sign is closed to a triangle.
    Required,
    /// No material may be taken off: a circle in the sign.
    Prohibited,
}

/// What a sign of surface texture says. Empty words are not written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    /// Whether material is taken off.
    pub removal: Removal,
    /// The sign holds for all faces around the outline: a circle at the bar.
    pub all_around: bool,
    /// The first requirement, such as "Ra 1.6".
    pub first: String,
    /// A second requirement, such as "Rz 6.3".
    pub second: String,
    /// The process, such as "ground".
    pub process: String,
    /// The lay: "=", "⟂", "X", "M", "C", "R" or "P".
    pub lay: String,
    /// The allowance for machining, such as "0.5".
    pub allowance: String,
}

impl Surface {
    /// The sign with its point at the origin, standing upright. Its width and height are given back with it.
    fn sign(&self, style: &Style) -> Result<(Ink, f64, f64)> {
        let h = style.height;
        let low = 1.4 * h;
        let high = if self.second.is_empty() { 3.0 * h } else { 4.2 * h };
        let slope = 1.0 / 3f64.sqrt();
        let (left, right) = (Vec2::new(-low * slope, low), Vec2::new(high * slope, high));
        let mut ink = Ink::default();
        ink.path(&[left, Vec2::new(0.0, 0.0), right], Pen::Thin);
        match self.removal {
            Removal::Any => {}
            Removal::Required => ink.line(left, Vec2::new(low * slope, low), Pen::Thin),
            Removal::Prohibited => ink.circle(Vec2::new(0.0, low * 2.0 / 3.0), low / 3.0, Pen::Thin),
        }
        let mut end = right.x;
        let begin = right.x + 1.0;
        let under = high - h - 0.7;
        // Letters such as g reach below their line by a third of the height
        let over = high + 0.7 + 0.35 * h;
        for (text, y) in [(&self.first, under), (&self.second, under - h - 0.7), (&self.process, over)] {
            if !text.is_empty() {
                ink.write(Vec2::new(begin, y), h, Anchor::Left, text.as_str());
                end = end.max(begin + width(text, h)?);
            }
        }
        if end > right.x || self.all_around {
            ink.line(right, Vec2::new(end.max(right.x + h) + 0.5, high), Pen::Thin);
        }
        if self.all_around {
            ink.circle(right, 0.3 * h, Pen::Thin);
        }
        if !self.lay.is_empty() {
            let x = (0.3 + h) * slope + 1.0;
            ink.write(Vec2::new(x, 0.3), h, Anchor::Left, self.lay.as_str());
            end = end.max(x + width(&self.lay, h)?);
        }
        if !self.allowance.is_empty() {
            width(&self.allowance, h)?;
            ink.write(Vec2::new(-low * slope - 0.5, 0.3), h, Anchor::Right, self.allowance.as_str());
        }
        let top = if self.process.is_empty() { high } else { over + h };
        Ok((ink, end, top))
    }
}

/// A sign of surface texture at the place `on` of a line of the view; `outward` points out of the material. The sign
/// stands on the line where its words can then be read from below or from the right; where they cannot, it stands
/// upright on a leader with an arrow at `on`.
pub fn surface_sign(on: Vec2, outward: Vec2, surface: &Surface, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[on, outward])?;
    let out = outward.unit().ok_or_else(|| Error::argument("a surface sign needs a way out of the material"))?;
    let (sign, width, top) = surface.sign(style)?;
    let angle = turn(angle_of(out) - FRAC_PI_2 + PI) - PI;
    if angle > -FRAC_PI_2 + 1e-7 && angle <= FRAC_PI_2 + 1e-7 {
        return sign.placed(1.0, angle, on);
    }
    // Far enough that the sign does not reach back over the part
    let reach = if out.y < -TINY { top + 2.0 * style.height } else { 3.0 * style.height };
    // A level face of a leader would run on into its shelf: the elbow is lifted then
    let lift = if out.y.abs() < 0.3 { 2.0 * style.height } else { 0.0 };
    let side = unit(if out.x < 0.0 { PI } else { TAU }) * (2.0 * style.height);
    let elbow = on + out * reach + side + Vec2::new(0.0, lift);
    let mut ink = head(on, (on - elbow) / (on - elbow).length(), &Style { head: Head::Filled, ..*style });
    ink.line(on, elbow, Pen::Thin);
    let margin = style.height * 1.5;
    let (begin, end) =
        if out.x < 0.0 { (elbow.x - margin - width, elbow.x) } else { (elbow.x, elbow.x + margin + width) };
    ink.line(Vec2::new(begin, elbow.y), Vec2::new(end, elbow.y), Pen::Thin);
    ink.add(sign.placed(1.0, 0.0, Vec2::new(begin + margin, elbow.y))?);
    Ok(ink)
}
