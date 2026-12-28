// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curves that the borders of letters are made of: those of the font, or cubic splines in the place of its parabolas.

use super::outline::{Contour, Outline, Piece};
use num::Vec2;

/// Which curves the borders of letters have. Letters stand in the same places with both: they are set by the curves of
/// the font.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curves {
    /// Those of the font itself.
    #[default]
    Font,
    /// A cubic spline in the place of each parabola, for letters that have to agree with those of a program that draws
    /// them so. It goes through both ends and the middle of the parabola, with the distances between these points as
    /// parameters, and has no curvature at its ends: the natural spline through three points. Between them it leaves the
    /// parabola. Where both halves are alike, that is by up to 2/27 of the height of the bow.
    ///
    /// Lines and cubic curves of the font stay as they are. So does a parabola whose middle is one of its ends: that is a
    /// straight line that turns around, and no spline goes through its three points.
    Cubic,
}

impl Curves {
    /// The contour with these curves, for measuring. Each spline is two pieces here, and one curve in the border.
    pub(super) fn contour(self, contour: &Contour) -> Contour {
        let drawn = |(start, piece): (Vec2, Piece)| match self.spline(start, piece) {
            Some(spline) => spline.pieces().to_vec(),
            None => vec![piece],
        };
        Contour { start: contour.start, pieces: contour.walk().flat_map(drawn).collect() }
    }

    /// All contours with these curves.
    pub(super) fn outline(self, outline: &Outline) -> Outline {
        Outline { contours: outline.contours.iter().map(|contour| self.contour(contour)).collect() }
    }

    /// The spline in the place of this piece, `None` when the piece stays as the font has it.
    pub(super) fn spline(self, start: Vec2, piece: Piece) -> Option<Natural> {
        match (self, piece) {
            (Curves::Cubic, Piece::Quadratic(pull, end)) => Natural::of(start, pull, end),
            _ => None,
        }
    }
}

/// A cubic spline on the parameters from 0 to 1 with one knot between them.
pub(super) struct Natural {
    pub knot: f64,
    pub points: [Vec2; 5],
}

impl Natural {
    fn of(start: Vec2, pull: Vec2, end: Vec2) -> Option<Natural> {
        let middle = (start + pull * 2.0 + end) * 0.25;
        let (first, second) = (middle - start, end - middle);
        let (a, b) = (first.length(), second.length());
        if a == 0.0 || b == 0.0 {
            return None;
        }
        // With the lengths a and b as parameters, the second derivative grows evenly from 0 at the start to `bend` in the
        // middle and falls back to 0. Both halves have the same slope there: that gives `bend`.
        let (first, second) = (first * (1.0 / a), second * (1.0 / b));
        let bend = (second - first) * (3.0 / (a + b));
        let leaving = start + (first - bend * (a / 6.0)) * (a / 3.0);
        let before = middle - (first + bend * (a / 3.0)) * (a / 3.0);
        let coming = end - (second + bend * (b / 6.0)) * (b / 3.0);
        // The first half has the points start, leaving, before, middle. As the spline is smooth at its knot, its own middle
        // point lies on the line from `leaving` through `before`.
        let top = before + (before - leaving) * (b / a);
        Some(Natural { knot: a / (a + b), points: [start, leaving, top, coming, end] })
    }

    /// Its two halves as Bézier curves.
    fn pieces(&self) -> [Piece; 2] {
        let [_, leaving, top, coming, end] = self.points;
        let between = |a: Vec2, b: Vec2| a + (b - a) * self.knot;
        let (before, after) = (between(leaving, top), between(top, coming));
        [Piece::Cubic(leaving, before, between(before, after)), Piece::Cubic(after, coming, end)]
    }
}
