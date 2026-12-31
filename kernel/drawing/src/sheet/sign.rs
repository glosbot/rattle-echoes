// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Small signs on a sheet: the sign of the projection method and the arrow to north.

use super::fit;
use crate::ink::{Anchor, Ink, Pen};
use num::{Error, Result, Vec2};

/// The order in which the views of a drawing stand (ISO 5456-2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Angle {
    /// First-angle projection (ISO E): the view from the left stands on the right, the view from above below.
    First,
    /// Third-angle projection (ISO A): each view stands on the side from which one looks.
    Third,
}

/// The sign of the projection method: a cut-off cone seen from its side and from its end, with their centre lines.
/// `at` is the lower left corner of its box, which is [`projection_sign_width`] wide and `size` high, `size` being the
/// large diameter; the small one is half of it, the cone as long as `size`. In first angle the side view is left of the
/// end view, in third angle right of it; the small end of the cone points left in both.
pub fn projection_sign(at: Vec2, size: f64, angle: Angle) -> Result<Ink> {
    if !(size > 0.0 && size.is_finite()) {
        return Err(Error::argument("the sign needs a size above 0"));
    }
    super::on_paper(at)?;
    let (large, small, gap) = (size / 2.0, size / 4.0, 0.4 * size);
    let middle = at.y + large;
    let (cone, round) = match angle {
        Angle::First => (at.x, at.x + size + gap + large),
        Angle::Third => (at.x + size + gap, at.x + large),
    };
    let mut ink = Ink::default();
    let corner = |x: f64, y: f64| Vec2::new(x, middle + y);
    ink.path(
        &[
            corner(cone, small),
            corner(cone + size, large),
            corner(cone + size, -large),
            corner(cone, -small),
            corner(cone, small),
        ],
        Pen::Visible,
    );
    let centre = Vec2::new(round, middle);
    ink.circle(centre, large, Pen::Visible);
    ink.circle(centre, small, Pen::Visible);
    let over = 0.1 * size;
    ink.line(corner(cone - over, 0.0), corner(cone + size + over, 0.0), Pen::Centre);
    ink.line(corner(round - large - over, 0.0), corner(round + large + over, 0.0), Pen::Centre);
    ink.line(corner(round, -large - over), corner(round, large + over), Pen::Centre);
    Ok(ink)
}

/// The width of [`projection_sign`].
pub fn projection_sign_width(size: f64) -> f64 {
    2.4 * size
}

/// An arrow to north with an "N" over it. `at` is the middle of its foot, `length` that of the arrow, `turn` the angle
/// of north from the top of the paper, counter-clockwise, in radians.
pub fn north_arrow(at: Vec2, length: f64, turn: f64) -> Result<Ink> {
    if !(length > 0.0 && length.is_finite() && turn.is_finite()) {
        return Err(Error::argument("a north arrow needs a length above 0"));
    }
    super::on_paper(at)?;
    let way = Vec2::new(-turn.sin(), turn.cos());
    let side = Vec2::new(way.y, -way.x);
    let tip = at + way * length;
    let mut ink = Ink::default();
    ink.line(at, tip, Pen::Thin);
    let back = tip - way * (length * 0.35);
    ink.fill(&[tip, back - side * (length * 0.14), back + way * (length * 0.08)]);
    ink.path(&[tip, back + side * (length * 0.14), back + way * (length * 0.08)], Pen::Thin);
    let height = (length * 0.25).max(fit::SMALLEST);
    let name = tip + way * (height * 1.2) - Vec2::new(0.0, height / 2.0);
    ink.write(name, height, Anchor::Middle, "N");
    Ok(ink)
}
