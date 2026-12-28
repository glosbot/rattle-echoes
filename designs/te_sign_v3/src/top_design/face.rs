// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The top design in one piece: a strip along every stroke of the drawing, and one along the outline of the sign.

use crate::artwork::{INCH, Size};
use crate::board::{Board, Silhouette};
use crate::halving::Halving;
use crate::lattice::{Beyond, Lattice, OVERLAP, into_component};
use crate::trace::Trace;
use cad::python::text;
use cad::*;

/// The name of the design in one piece.
const NAME: &str = "top_design";

/// How the design is cut in two.
pub const HALVING: Halving = Halving {
    layer: NAME,
    names: ["top_design_A", "top_design_B"],
    tag: "04_top",
    hint: "same global seam as the holder",
};

/// The design before it is cut in two. Lengths in millimetres.
#[derive(Debug)]
pub struct Face<'a> {
    /// The empty component into which it is built.
    pub component: &'a Component,
    /// The size of the sign.
    pub size: Size,
    /// Where its back lies: on the flush plane.
    pub back: f64,
    /// How thick it is.
    pub thickness: f64,
    /// How wide its strips are.
    pub strip: f64,
    /// Whether a strip runs along the outline.
    pub border: bool,
    /// Whether the strips end at the outline.
    pub clipped: bool,
}

impl Face<'_> {
    /// Its strips. Only a free end is closed square. At a node the disc makes the corner, and the strips only have to reach
    /// into it.
    pub fn strips(&self) -> Lattice {
        let half_width = self.strip / 2.0;
        Lattice::of(&Trace::whole(), self.size, half_width, Beyond { at_node: OVERLAP, at_free_end: half_width })
    }

    /// Builds it with these strips, which are its own.
    #[track_caller]
    pub fn build(&self, strips: &Lattice) -> Result<BRepBody> {
        let board = Board::new(self.component, "04_top_design", self.back, self.thickness)?;
        let silhouette = Silhouette::of(self.size)?;
        let details = format!(" (strips={}, discs={})", strips.lines.len(), strips.nodes.len());
        let temporary = strips.in_one_piece(self.component, self.back, self.thickness, NAME, &details)?;
        let mut border = None;
        if self.border {
            let (name, body, what) = ("04_top_border", "top_border_ring", "top border strip");
            border = Some(board.rim(name, &silhouette, self.strip, body, what)?);
        }
        let whole = into_component(self.component, &temporary)?;
        if let Some(border) = border {
            board.join(&whole, &[border])?;
        }
        whole.set_name(NAME)?;
        if self.clipped {
            let (name, body, what) = ("04_top_clip", "top_design_clip", "top design clip");
            board.trim(&whole, board.piece(name, &silhouette.corners, body, what)?)?;
            whole.set_name(NAME)?;
        }
        Ok(whole)
    }
}

/// What the top design has to hide: the panels base behind it.
#[derive(Clone, Copy, Debug)]
pub struct Covered {
    /// How wide its strips are, in inches.
    pub strip_width_in: f64,
    /// How wide its border in the groove of the wall is, in millimetres.
    pub border_width_mm: f64,
}

impl Covered {
    /// How wide the wood is that one must not see, in millimetres: the strips or the border.
    pub fn footprint(&self) -> f64 {
        (self.strip_width_in * INCH).max(self.border_width_mm)
    }
}

/// How wide the strips have to be, in inches: as wide as wished, or as those of the base with a margin on each side.
///
/// The top design hides all of the base, also its border and the groove around it.
pub fn strip_width_in(wished: f64, margin: f64, base: Covered) -> Result<f64> {
    if wished <= 0.0 {
        return Err(Stop::value(format!("Top strip width must be positive, got {} in", text(wished))));
    }
    if margin < 0.0 {
        return Err(Stop::value(format!("Top coverage margin must be >= 0, got {} in", text(margin))));
    }
    let width = wished.max(base.strip_width_in + 2.0 * margin);
    let (top, hidden) = (width * INCH, base.footprint());
    if top + 1e-6 < hidden {
        return Err(Stop::value(format!(
            "top_design coverage FAILED (B3): top strip {top:.2} mm < panels_base footprint {hidden:.2} mm (max of \
             strip/border) — the panels_base or its wall groove would show from the top; raise top_strip_width_in or \
             top_coverage_margin_in"
        )));
    }
    Ok(width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_is_wide_enough_for_the_base() {
        // The default base has strips of 1.5 inches; a quarter of an inch more at each side makes 2.
        let base = Covered { strip_width_in: 1.5, border_width_mm: 20.0 };
        assert_eq!(strip_width_in(1.75, 0.25, base).unwrap(), 2.0);
        assert_eq!(strip_width_in(2.25, 0.25, base).unwrap(), 2.25);
    }

    #[test]
    fn a_wide_border_must_not_look_out() {
        let base = Covered { strip_width_in: 0.5, border_width_mm: 60.0 };
        let stop = strip_width_in(1.75, 0.25, base).unwrap_err();
        assert!(
            stop.text.starts_with("top_design coverage FAILED (B3): top strip 44.45 mm < panels_base footprint 60.00")
        );
    }
}
