// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Arrowheads, the reading angle of words and the lines that leave the part.

use super::{Head, Style, TINY};
use crate::ink::{Ink, Pen};
use num::{Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) fn unit(angle: f64) -> Vec2 {
    Vec2::new(angle.cos(), angle.sin())
}

/// The vector turned by a quarter turn to the left.
pub(super) fn left(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

pub(super) fn angle_of(v: Vec2) -> f64 {
    v.y.atan2(v.x)
}

/// The angle in [0, a full turn).
pub(super) fn turn(angle: f64) -> f64 {
    let rest = angle.rem_euclid(TAU);
    if TAU - rest < 1e-9 { 0.0 } else { rest }
}

pub(super) fn point2(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.y)
}

/// The angle at which words along a line of this angle are read: from below or from the right (ISO 129-1), so it lies
/// above -90 degrees and up to 90.
pub(super) fn reading(angle: f64) -> f64 {
    let mut a = angle.rem_euclid(TAU);
    if a > PI {
        a -= TAU;
    }
    // Lines that are upright but for the last digits count as upright
    if a > FRAC_PI_2 + 1e-7 {
        a -= PI;
    } else if a <= -FRAC_PI_2 + 1e-7 {
        a += PI;
    }
    a
}

/// The head of a line that ends at `tip` and points in the direction `way` (a unit vector).
pub(super) fn head(tip: Vec2, way: Vec2, style: &Style) -> Ink {
    let mut ink = Ink::default();
    let a = style.arrow;
    let back = tip - way * a;
    let side = left(way) * (a * style.half_angle.tan());
    match style.head {
        Head::Filled => ink.fill(&[tip, back + side, back - side]),
        Head::Open => ink.path(&[back + side, tip, back - side], Pen::Thin),
        Head::Dot => ink.dot(tip, a / 5.0),
        Head::Oblique => {
            let half = unit(angle_of(way) + PI / 4.0) * (a / 2.0);
            ink.line(tip - half, tip + half, Pen::Thin);
        }
        Head::None => {}
    }
    ink
}

/// Whether this end has a length, so that it can stand outside the line and point inwards.
pub(super) fn is_long(style: &Style) -> bool {
    matches!(style.head, Head::Filled | Head::Open)
}

/// The extension line from a point of the part to its foot on the dimension line: a gap at the point, a little past the
/// foot. Nothing when the point lies on the dimension line.
pub(super) fn extension(point: Vec2, foot: Vec2, style: &Style) -> Ink {
    let mut ink = Ink::default();
    let along = foot - point;
    let length = along.length();
    if length > style.gap + TINY {
        let way = along / length;
        ink.line(point + way * style.gap, foot + way * style.overshoot, Pen::Thin);
    }
    ink
}
