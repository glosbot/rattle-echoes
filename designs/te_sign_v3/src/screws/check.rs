// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Whether the screws go together with the widths that can be set, before anything is built.

use super::{APART, BASE_INSET, INSERT, INSERT_POCKET, KeepOut, Screws, Site, TOP_HEAD_DEPTH, TOP_INSET, TOP_WEB};
use crate::plane::{distance, distance_to_border};
use crate::stack::{PANELS_BASE, WALL_WIDTH, WallLayers};
use crate::walls::HALVES;
use cad::python::text;
use cad::{Result, Stop};

/// What is lost to rounding.
const TINY: f64 = 1e-6;

/// The measures of the sign that can be set and that the screws depend on.
#[derive(Clone, Copy, Debug)]
pub struct Widths {
    /// The recess for the head of a base screw, in the back of the back panel. The original means the head of a top screw
    /// here, whose recess however is always `TOP_HEAD` wide.
    pub head: f64,
    /// The border of the panels base.
    pub border: f64,
    /// Its play in the groove of the wall.
    pub play: f64,
    /// How thick the panels are.
    pub polycarbonate: f64,
    /// How thick the top design is.
    pub top_design: f64,
}

impl Widths {
    /// The groove of the wall, in which the border of the panels base lies.
    pub fn groove(&self) -> f64 {
        self.border + self.play
    }

    /// Between which distances from the outline something round of this diameter lies wholly in the border.
    fn in_border(&self, diameter: f64) -> (f64, f64) {
        let lip = WALL_WIDTH - self.groove();
        (lip + self.play + diameter / 2.0, WALL_WIDTH - diameter / 2.0)
    }
}

/// Stops with everything that does not go together. The numbers of the rows are those of the original, which has more of
/// them: rows that compare only fixed measures are unit tests of `screws` and `stack` here.
pub fn check(wall: WallLayers, widths: &Widths, screws: &Screws, site: &Site) -> Result<()> {
    let mut faults = check_widths(wall, widths);
    faults.extend(check_places(widths, screws, site)?);
    match faults.is_empty() {
        true => Ok(()),
        false => {
            let faults = faults.join(" | ");
            Err(Stop::value(format!("validate_fastener_configs FAILED (n={}): {faults}", wall.count())))
        }
    }
}

fn check_widths(wall: WallLayers, widths: &Widths) -> Vec<String> {
    let mut faults = Vec::new();
    let left = widths.top_design - TOP_WEB;
    if INSERT_POCKET > left + TINY {
        faults.push(format!(
            "[row2] insert_len+1 ({INSERT_POCKET:.1}) > top_thk - web ({left:.1}); the blind insert would break the \
             design face (top_thk {}, web {})",
            text(widths.top_design),
            text(TOP_WEB)
        ));
    }
    let (least, most) = widths.in_border(widths.head);
    if TOP_INSET < least - TINY || TOP_INSET > most + TINY {
        faults.push(format!(
            "[row15] fastener_axis_inset_mm {} mm outside the F1 sandwich band [{least:.2},{most:.2}] mm — the F1 head \
             counterbore (Ø{}) there would run OFF the border ring (over the lip inner edge / past the outline)",
            text(TOP_INSET),
            text(widths.head)
        ));
    }
    let web = PANELS_BASE - widths.polycarbonate - TOP_HEAD_DEPTH;
    if web < 8.0 - TINY {
        faults.push(format!(
            "[row16] F1 counterbore web {web:.2} mm (= base_thk {} - poly {} - counterbore {}) < 8.0 mm — the F1 head \
             counterbore would break into the polycarb rebate; shorten the counterbore or thin the polycarb",
            text(PANELS_BASE),
            text(widths.polycarbonate),
            text(TOP_HEAD_DEPTH)
        ));
    }
    let lip = WALL_WIDTH - widths.groove();
    if lip < 10.0 - TINY {
        faults.push(format!(
            "[row5] outer lip {lip:.2} mm (= {} - {}) < 10 mm (too thin to conceal the panels_base border)",
            text(WALL_WIDTH),
            text(widths.groove())
        ));
    }
    if let Err(stop) = wall.rebate(widths.polycarbonate) {
        faults.push(format!("[row6] {}", stop.text));
    }
    faults
}

fn check_places(widths: &Widths, screws: &Screws, site: &Site) -> Result<Vec<String>> {
    let mut faults = Vec::new();
    // The places were rounded after they were found, so they are looked at once more.
    let keep_out = KeepOut::of(site)?;
    for (half, name) in HALVES.iter().enumerate() {
        for place in &screws.top[half] {
            if let Some(reason) = keep_out.reason(half, *place) {
                let (x, y) = place;
                faults.push(format!("[row7] fastener ({x:.1},{y:.1}) in half {name} violates the {reason} keep-out"));
            }
        }
    }
    let (least, most) = widths.in_border(INSERT);
    if BASE_INSET < least - TINY || BASE_INSET > most + TINY {
        faults.push(format!(
            "[row13] base_axis_inset {} mm outside the base insert band [{least:.2},{most:.2}] mm — no solid base border \
             behind it",
            text(BASE_INSET)
        ));
    }
    for (half, name) in HALVES.iter().enumerate() {
        for (x, y) in &screws.base[half] {
            let inset = distance_to_border((*x, *y), site.outline);
            if inset < least - TINY || inset > most + TINY {
                faults.push(format!(
                    "[row13_points] base fastener ({x:.1},{y:.1}) in half {name} inset {inset:.2} mm outside the base \
                     insert band [{least:.2},{most:.2}] mm — no solid base border behind it"
                ));
            }
        }
    }
    for (half, name) in HALVES.iter().enumerate() {
        for base in &screws.base[half] {
            for top in screws.top[half].iter().filter(|top| distance(*base, **top) < APART - TINY) {
                faults.push(format!(
                    "[row14] tier-2 base ({:.1},{:.1}) is {:.1} mm < 2*insert_od ({APART:.1} mm) from tier-1 \
                     ({:.1},{:.1}) in half {name}",
                    base.0,
                    base.1,
                    distance(*base, *top),
                    top.0,
                    top.1
                ));
            }
        }
    }
    Ok(faults)
}

#[cfg(test)]
mod tests {
    use super::super::tests::SQUARE;
    use super::*;

    const WIDTHS: Widths = Widths { head: 14.0, border: 20.0, play: 0.5, polycarbonate: 6.35, top_design: 19.05 };

    fn faults(widths: Widths) -> String {
        check_widths(WallLayers::new(5).unwrap(), &widths).join(" | ")
    }

    #[test]
    fn the_screws_stand_in_the_border() {
        let near = |band: (f64, f64), least: f64, most: f64| (band.0 - least).abs() + (band.1 - most).abs() < 1e-9;
        assert!(near(WIDTHS.in_border(14.0), 25.1, 31.1) && near(WIDTHS.in_border(INSERT), 24.45, 31.75));
        assert_eq!(faults(WIDTHS), "");
    }

    #[test]
    fn widths_that_do_not_go_together_are_named() {
        assert!(faults(Widths { top_design: 18.0, ..WIDTHS }).starts_with("[row2]"));
        assert!(faults(Widths { head: 24.0, ..WIDTHS }).starts_with("[row15]"));
        assert!(faults(Widths { polycarbonate: 8.0, ..WIDTHS }).starts_with("[row16]"));
        assert!(faults(Widths { border: 28.0, ..WIDTHS }).starts_with("[row5]"));
        assert!(faults(Widths { polycarbonate: 20.0, ..WIDTHS }).contains("[row6]"));
    }

    #[test]
    fn a_place_that_was_changed_by_hand_is_found() {
        let square = SQUARE();
        let site = square.site();
        let mut screws = Screws::place(&site).unwrap();
        let wall = WallLayers::new(5).unwrap();
        assert_eq!(check(wall, &WIDTHS, &screws, &site), Ok(()));
        screws.top[0][0] = (1000.0, 27.85);
        assert!(check(wall, &WIDTHS, &screws, &site).unwrap_err().text.contains("[row7]"));
        screws.base[1][0] = (1960.0, 60.0);
        assert!(check(wall, &WIDTHS, &screws, &site).unwrap_err().text.contains("[row13_points]"));
    }
}
