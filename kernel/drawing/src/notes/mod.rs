// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What is put on a view of a drawing: dimensions, centre lines, leaders and notes, thread signs, surface and tolerance
//! signs and weld signs. Everything comes back as [`Ink`] on the paper.
//!
//! One rule for places and sizes: **all points are places on the paper, in millimetres**, where the view stands. The
//! scale of the view stands in [`Style::scale`], and every size that a function measures is the length on the paper
//! divided by that scale: the size of the part. Sizes that the caller gives as numbers (a thread, a hole, a tolerance)
//! are sizes of the part. Lengths of the drawing itself (letter height, gaps, arrows, the distance of dimension lines)
//! are millimetres on paper and do not change with the scale.
//!
//! After ISO 129-1 (dimensions), ISO 128 (lines), ISO 286 (fits), ISO 6410 (threads), ISO 21920 and ISO 1302 (surfaces),
//! ISO 1101 and ISO 5459 (tolerances of form and place), ISO 13715 (edges) and ISO 2553 (welds).

mod angle;
mod arrow;
mod block;
mod centre;
mod fits;
mod holes;
mod leader;
mod linear;
mod measure;
mod radial;
mod signs;
mod surface;
mod threads;
mod weld;

pub use angle::{angle_between, angular, arc_length};
pub use block::{Label, Tolerance, number};
pub use centre::{centre_between, centre_line, centre_mark, centre_marks_of, pitch_circle, symmetry_mark};
pub use fits::{Deviations, deviations};
pub use holes::{Bend, HoleNote, Screwed, bend_note, hole_note};
pub use leader::{leader, note};
pub use linear::{Direction, baseline, chain, linear, ordinate, symmetrical};
pub use measure::measured;
pub use radial::{chamfer, diameter, diameter_linear, radius};
pub use signs::{Control, Feature, datum, datum_target, edge_sign, tolerance_frame, tolerance_leader};
pub use surface::{Removal, Surface, surface_sign};
pub use threads::{ThreadSign, ThreadView, thread_end, thread_side};
pub use weld::{Bead, Weld, WeldKind, weld_sign};

use crate::ink::Ink;
use num::{Error, Result, Vec2};

/// The smallest length on paper that is not zero, in millimetres.
const TINY: f64 = 1e-7;

/// How the end of a dimension line or of a leader looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Head {
    /// A filled closed arrow: the usual one.
    #[default]
    Filled,
    /// An arrow of two lines.
    Open,
    /// A filled dot.
    Dot,
    /// A short oblique stroke.
    Oblique,
    /// Nothing.
    None,
}

/// How dimensions and signs look. All lengths are millimetres on paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The height of capital letters. ISO 3098: 2.5, 3.5, 5.
    pub height: f64,
    /// The length of an arrowhead.
    pub arrow: f64,
    /// Half of the angle of an arrowhead, in radians.
    pub half_angle: f64,
    /// The end of dimension lines.
    pub head: Head,
    /// The space between a point of the part and the beginning of its extension line.
    pub gap: f64,
    /// How far an extension line goes past the dimension line.
    pub overshoot: f64,
    /// The space between a line and the words above it.
    pub text_gap: f64,
    /// The distance between two dimension lines, one above the other.
    pub spacing: f64,
    /// Millimetres on paper for one millimetre of the part: 2 for the scale 2:1.
    pub scale: f64,
    /// The largest number of digits after the decimal sign; zeros at the end are left off.
    pub decimals: u8,
    /// Whether the decimal sign is a comma, as ISO 80000-1 allows beside the point.
    pub comma: bool,
}

impl Default for Style {
    fn default() -> Style {
        Style {
            height: 3.5,
            arrow: 3.5,
            half_angle: 15f64.to_radians(),
            head: Head::Filled,
            gap: 1.0,
            overshoot: 2.0,
            text_gap: 1.0,
            spacing: 8.0,
            scale: 1.0,
            decimals: 2,
            comma: false,
        }
    }
}

impl Style {
    /// The same style for a view of another scale.
    pub fn scaled(self, scale: f64) -> Style {
        Style { scale, ..self }
    }

    /// Refuses sizes that cannot be drawn.
    pub fn check(&self) -> Result<()> {
        let above = |v: f64| v > 0.0 && v.is_finite();
        let from = |v: f64| v >= 0.0 && v.is_finite();
        if !(above(self.height) && above(self.arrow) && above(self.scale) && above(self.spacing)) {
            return Err(Error::argument("letter height, arrow, spacing and scale of a style are above 0"));
        }
        if !(from(self.gap) && from(self.overshoot) && from(self.text_gap)) {
            return Err(Error::argument("the gaps of a style are not below 0"));
        }
        if !(self.half_angle > 0.0 && self.half_angle < 1.0) || self.decimals > 9 {
            return Err(Error::argument("the arrow angle of a style is small and above 0, its decimals at most 9"));
        }
        Ok(())
    }
}

/// Refuses places that are no numbers or lie beyond any sheet (1e9 mm), where the digits run out.
fn places(points: &[Vec2]) -> Result<()> {
    if points.iter().all(|p| p.x.abs() <= 1e9 && p.y.abs() <= 1e9) {
        Ok(())
    } else {
        Err(Error::argument("a place on a drawing is a number below 1e9 mm"))
    }
}

/// Ink of several pieces.
fn joined(pieces: impl IntoIterator<Item = Result<Ink>>) -> Result<Ink> {
    let mut ink = Ink::default();
    for piece in pieces {
        ink.add(piece?);
    }
    Ok(ink)
}
