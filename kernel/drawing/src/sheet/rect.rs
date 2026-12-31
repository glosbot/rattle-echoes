// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Boxes on the paper, along its axes.

use crate::ink::{Ink, Pen};
use num::Vec2;

/// A box along the axes of the paper, from the lower left to the upper right corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// The lower left corner.
    pub low: Vec2,
    /// The upper right corner.
    pub high: Vec2,
}

impl Default for Rect {
    fn default() -> Rect {
        Rect { low: Vec2::ZERO, high: Vec2::ZERO }
    }
}

impl Rect {
    /// From the left, bottom, right and top sides.
    pub fn new(left: f64, bottom: f64, right: f64, top: f64) -> Rect {
        Rect { low: Vec2::new(left, bottom), high: Vec2::new(right, top) }
    }

    /// The box with two opposite corners.
    pub fn spanned(a: Vec2, b: Vec2) -> Rect {
        Rect::new(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
    }

    /// The width.
    pub fn width(&self) -> f64 {
        self.high.x - self.low.x
    }

    /// The height.
    pub fn height(&self) -> f64 {
        self.high.y - self.low.y
    }

    /// The point in the middle.
    pub fn centre(&self) -> Vec2 {
        (self.low + self.high) / 2.0
    }

    /// The same box moved.
    pub fn moved(&self, by: Vec2) -> Rect {
        Rect { low: self.low + by, high: self.high + by }
    }

    /// The box grown by the same length on every side.
    pub fn grown(&self, by: f64) -> Rect {
        Rect::new(self.low.x - by, self.low.y - by, self.high.x + by, self.high.y + by)
    }

    /// The smallest box around both.
    pub fn join(&self, other: &Rect) -> Rect {
        let low = Vec2::new(self.low.x.min(other.low.x), self.low.y.min(other.low.y));
        Rect { low, high: Vec2::new(self.high.x.max(other.high.x), self.high.y.max(other.high.y)) }
    }

    /// Whether a place is inside or on the border, with 1e-9 mm of room.
    pub fn holds(&self, p: Vec2) -> bool {
        let room = 1e-9;
        p.x >= self.low.x - room && p.y >= self.low.y - room && p.x <= self.high.x + room && p.y <= self.high.y + room
    }

    /// Whether another box lies in this one, with 1e-6 mm of room.
    pub fn contains(&self, other: &Rect) -> bool {
        self.holds(other.low + Vec2::new(1e-6, 1e-6)) && self.holds(other.high - Vec2::new(1e-6, 1e-6))
    }

    /// Whether the insides of two boxes have a place in common; touching borders don't count.
    pub fn overlaps(&self, other: &Rect) -> bool {
        let room = 1e-6;
        self.low.x < other.high.x - room
            && other.low.x < self.high.x - room
            && self.low.y < other.high.y - room
            && other.low.y < self.high.y - room
    }

    /// Draws its border.
    pub fn draw(&self, ink: &mut Ink, pen: Pen) {
        let (a, b) = (self.low, self.high);
        ink.path(&[a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y), a], pen);
    }

    /// Fills it black.
    pub fn fill(&self, ink: &mut Ink) {
        let (a, b) = (self.low, self.high);
        ink.fill(&[a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)]);
    }
}
