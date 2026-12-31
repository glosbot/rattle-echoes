// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A view of a part before and after it has its place on the sheet.

use super::fit;
use super::rect::Rect;
use crate::ink::{Anchor, Ink};
use num::{Error, Result, Vec2};

/// The height of the title under a view, in millimetres.
pub const TITLE: f64 = 3.5;
/// The room between a view and its title, in millimetres.
const UNDER: f64 = 2.5;

/// A view of a part, in millimetres of the part, x to the right and y up.
#[derive(Clone, Debug, Default)]
pub struct PartView {
    /// What is drawn.
    pub ink: Ink,
    /// The box that the view takes, in millimetres of the part.
    pub bounds: Rect,
    /// Written under the view; empty for none.
    pub title: String,
}

impl PartView {
    /// A view of this ink, with the box around it. An argument when nothing is drawn.
    pub fn new(ink: Ink) -> Result<PartView> {
        let [low, high] = ink.bounds()?.ok_or_else(|| Error::argument("a view with nothing in it has no place"))?;
        Ok(PartView { ink, bounds: Rect { low, high }, title: String::new() })
    }

    /// The same with a title under it.
    pub fn titled(mut self, title: impl Into<String>) -> PartView {
        self.title = title.into();
        self
    }

    /// The box of the view and of its title at a scale, about the point (0, 0) of the view on the paper.
    pub(crate) fn area(&self, scale: f64) -> Result<Rect> {
        self.check(scale)?;
        let mut area = Rect { low: self.bounds.low * scale, high: self.bounds.high * scale };
        if !self.title.is_empty() {
            let half = fit::width(&self.title, TITLE)? / 2.0;
            let middle = area.centre().x;
            let below = area.low.y - UNDER - TITLE;
            area = Rect::new(area.low.x.min(middle - half), below, area.high.x.max(middle + half), area.high.y);
        }
        Ok(area)
    }

    /// Where it comes when its point (0, 0) is put at `origin`.
    pub(crate) fn placed(&self, scale: f64, origin: Vec2) -> Result<Placed> {
        self.check(scale)?;
        let rect = Rect { low: origin + self.bounds.low * scale, high: origin + self.bounds.high * scale };
        Ok(Placed { scale, origin, rect })
    }

    /// Its ink on the paper, with the title.
    pub(crate) fn ink_on_paper(&self, at: &Placed) -> Result<Ink> {
        let mut ink = self.ink.placed(at.scale, 0.0, at.origin)?;
        if !self.title.is_empty() {
            let under = Vec2::new(at.rect.centre().x, at.rect.low.y - UNDER - TITLE);
            ink.write(under, TITLE, Anchor::Middle, self.title.clone());
        }
        Ok(ink)
    }

    fn check(&self, scale: f64) -> Result<()> {
        if !(scale > 0.0 && scale.is_finite()) {
            return Err(Error::argument("a scale is above 0"));
        }
        let Rect { low, high } = self.bounds;
        if !(low.x <= high.x && low.y <= high.y && (high - low).length().is_finite()) {
            return Err(Error::argument("the box of a view has no size"));
        }
        if self.ink.is_empty() {
            return Err(Error::argument(format!("the view \"{}\" has nothing in it", self.title)));
        }
        Ok(())
    }
}

/// A view on the paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Millimetres of paper for one millimetre of the part.
    pub scale: f64,
    /// Where the point (0, 0) of the view is on the paper.
    pub origin: Vec2,
    /// The box of the view on the paper, without its title.
    pub rect: Rect,
}

impl Placed {
    /// Where a point of the view (in millimetres of the part) is on the paper: for dimensions and balloons.
    pub fn point(&self, p: Vec2) -> Vec2 {
        self.origin + p * self.scale
    }

    /// The other way: which point of the view lies at a place of the paper.
    pub fn part(&self, p: Vec2) -> Vec2 {
        (p - self.origin) / self.scale
    }
}
