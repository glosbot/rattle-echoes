// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The section of the panels base: how wide and how high its parts are.

use crate::artwork::INCH;
use crate::stack::{PANELS_BASE, WALL_WIDTH, check_polycarbonate};
use cad::python::text;
use cad::{Result, Stop};

/// The widths that a user chooses.
#[derive(Clone, Copy, Debug)]
pub struct Widths {
    /// Of a strip, in inches: its middle and both rebates.
    pub strip_in: f64,
    /// Of a rebate, in inches.
    pub rebate_in: f64,
    /// Of the border in the groove of the wall, in millimetres.
    pub border: f64,
    /// How much wider than the border the groove is, in millimetres.
    pub play: f64,
    /// How thick the panels are, in millimetres. The rebate is as deep.
    pub panel: f64,
}

/// The measures of the base, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// How wide a strip is.
    pub strip: f64,
    /// How wide the high middle of a strip is.
    pub middle: f64,
    /// How wide a rebate is, on each side of the middle.
    pub rebate: f64,
    /// How wide the border is.
    pub border: f64,
    /// How wide the groove of the wall is.
    pub groove: f64,
    /// What stays of the wall outside of the groove.
    pub lip: f64,
    /// Where the base begins: on the floor of the groove.
    pub back: f64,
    /// The floor of the rebate, on which the panels lie.
    pub floor: f64,
    /// Where the base ends: in the flush plane.
    pub front: f64,
    /// How thick the panels are, and what lies in front of the floor. `front - floor` is not the same in its last digit.
    pub panel: f64,
}

impl Section {
    /// Works them out for a base that ends at the height `flush`. Stops at what does not go together.
    pub fn of(widths: &Widths, flush: f64) -> Result<Section> {
        let Widths { strip_in, rebate_in, border, play, panel } = *widths;
        let (strip, rebate_width) = (strip_in * INCH, rebate_in * INCH);
        let fault = |text: String| Err(Stop::value(format!("panels_base {text}")));
        if strip <= 0.0 {
            return fault(format!("strip width must be positive, got {} in", text(strip_in)));
        }
        if border <= 0.0 {
            return fault(format!("border width must be positive, got {} mm", text(border)));
        }
        if play < 0.0 {
            return fault(format!("fit clearance must be >= 0, got {} mm", text(play)));
        }
        let groove = border + play;
        let lip = WALL_WIDTH - groove;
        if lip <= 0.0 {
            let [border, play, groove, wall] = [border, play, groove, WALL_WIDTH].map(text);
            return fault(format!(
                "border {border} mm + fit clearance {play} mm = groove {groove} mm must be < wall thickness {wall} mm so \
                 an outer wall lip ({lip:.2} mm) remains to conceal the border"
            ));
        }
        check_polycarbonate(panel)?;
        let middle = strip - 2.0 * rebate_width;
        if middle <= 0.0 {
            return fault(format!(
                "came center land <= 0 (strip {strip:.2} - 2*rebate {rebate_width:.2} mm); reduce rebate width"
            ));
        }
        let (back, floor) = (flush - PANELS_BASE, flush - panel);
        Ok(Section { strip, middle, rebate: rebate_width, border, groove, lip, back, floor, front: flush, panel })
    }

    /// How far within the outline of the sign the border begins. The play is on this side of it. So the border ends in line
    /// with the inner side of the wall, where the strips end too, and all become one piece.
    pub fn border_from(&self) -> f64 {
        WALL_WIDTH - self.border
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The defaults of the design.
    const WIDTHS: Widths = Widths { strip_in: 1.5, rebate_in: 0.1875, border: 20.0, play: 0.5, panel: 6.35 };

    #[test]
    fn the_defaults_give_the_measures_in_the_readme() {
        let section = Section::of(&WIDTHS, 114.3).unwrap();
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(section.back, 95.25) && near(section.floor, 107.95) && near(section.front, 114.3));
        assert!(near(section.strip, 38.1) && near(section.middle, 28.575) && near(section.lip, 17.6));
        assert!(near(section.border_from(), 18.1));
    }

    #[test]
    fn what_does_not_go_together_is_refused() {
        let fault = |widths: Widths| Section::of(&widths, 114.3).unwrap_err().text;
        let wide = fault(Widths { border: 38.0, ..WIDTHS });
        assert!(wide.starts_with("panels_base border 38.0 mm + fit clearance 0.5 mm = groove 38.5 mm must be < wall"));
        assert!(
            fault(Widths { rebate_in: 0.75, ..WIDTHS }).starts_with("panels_base came center land <= 0 (strip 38.10")
        );
        assert!(
            fault(Widths { panel: 19.05, ..WIDTHS }).starts_with("polycarb thickness 19.05 mm must be < panels_base")
        );
    }
}
