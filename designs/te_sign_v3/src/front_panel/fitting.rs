// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Panels that are cut to their place.
//!
//! In the plan a panel goes to the middle lines of the strips around it. Moving its sides inwards to the rebate failed for
//! the panels with notches (P5 to P9). So a panel is built whole, and the panels base and the wall themselves are cut out
//! of it: what is left fits, whatever the strips look like at a node. The panels must neither touch the high middle of a
//! strip nor run into the wall.

use super::outline::{untangled, with_gap};
use crate::artwork::INCH;
use crate::board::{Board, is_sound};
use crate::body::combine;
use crate::lumps::{by_volume, keep_only, lumps};
use crate::plan::Panel;
use crate::stack::Span;
use cad::python::{Value, round, text};
use cad::*;

/// The strips of the panels base on which the panels lie, in inches.
#[derive(Clone, Copy, Debug)]
pub struct Came {
    /// How wide a strip is: its middle and both rebates.
    pub strip_width_in: f64,
    /// How wide a rebate is.
    pub rebate_width_in: f64,
}

impl Came {
    /// How wide the high middle of a strip is, in millimetres.
    pub fn middle(&self) -> f64 {
        self.strip_width_in * INCH - 2.0 * (self.rebate_width_in * INCH)
    }

    /// The edge of a panel lies by the gap, in millimetres, behind the high middle of the strip, and must still lie on the
    /// rebate.
    pub fn check_gap(&self, gap: f64) -> Result<()> {
        let (strip, rebate) = (self.strip_width_in * INCH, self.rebate_width_in * INCH);
        if self.middle() <= 0.0 {
            return Err(Stop::value(format!(
                "panel seat: came center land <= 0 (strip {strip:.2} - 2*rebate {rebate:.2} mm) — reduce \
                 pb_rebate_width_in"
            )));
        }
        if gap < 0.0 {
            return Err(Stop::value(format!("panel_seat_clearance_mm must be >= 0, got {} mm", text(gap))));
        }
        if gap >= rebate {
            return Err(Stop::value(format!(
                "panel_seat_clearance_mm {} mm >= ledge width {rebate:.2} mm — the panel edge would overrun the ledge; \
                 reduce the clearance or widen pb_rebate_width_in",
                text(gap)
            )));
        }
        Ok(())
    }
}

/// How the panels of a sign are made.
#[derive(Clone, Copy, Debug)]
pub struct Fitting<'a> {
    /// The component of the panels. Its bodies are those that the panels are cut with.
    pub component: &'a Component,
    /// Where the panels lie. They end in the flush plane.
    pub place: Span,
    /// Between the edge of a panel and what is around it, in millimetres.
    pub gap: f64,
    /// How much of the light a panel holds back on the screen, up to 1.
    pub opacity: f64,
}

/// The panels when they are done.
#[derive(Debug)]
pub struct Fitted {
    /// In the order of the plan.
    pub bodies: Vec<BRepBody>,
    /// The names of the panels of which corners fell off, and how many.
    corners: Vec<(String, usize)>,
    /// Of what the cutter was made.
    cut_by: &'static str,
    /// What is wrong with the panels. It is collected, so that one sees all of it at once.
    faults: Vec<String>,
}

impl Fitted {
    /// What is told about them, for a plan with these panels. `cut` says whether they were cut with the panels
    /// base and with the wall.
    pub fn facts(&self, plan: &[Panel], came: Came, gap: f64, cut: [bool; 2]) -> Vec<(&'static str, Value)> {
        let ids = plan.iter().map(|panel| Value::Text(panel.id.clone())).collect();
        let trims = self.corners.iter().map(|(id, count)| Value::Text(format!("{id}/{}x{count}", self.cut_by)));
        vec![
            ("cut_to_fit", Value::Bool(cut[0])),
            ("cut_wall", Value::Bool(cut[1])),
            ("seat_clearance_mm", Value::Float(round(gap, 3))),
            ("seat_inset_ref_mm", Value::Float(round(came.middle() / 2.0 + gap, 3))),
            ("panelized", Value::Bool(true)),
            ("panel_count", Value::Int(self.bodies.len() as i64)),
            ("panel_ids", Value::List(ids)),
            ("wall_trims", Value::List(trims.collect())),
        ]
    }
}

/// What the panels are cut with: a copy of the panels base and of the wall in one body, so that each panel needs one cut
/// instead of many.
struct Cutter {
    body: BRepBody,
    /// Of what it was made, for a message.
    made_of: &'static str,
    /// The last panel uses it up: a body that features of the history need cannot be deleted afterwards.
    used_up: bool,
}

/// What became of a panel after the cut.
enum Cut {
    /// It, and how many corners fell off.
    Done(BRepBody, usize),
    /// Nothing usable is left of it, and why.
    Lost(String),
}

impl Fitting<'_> {
    /// Builds all panels. `base` and `wall` are copies of the bodies of these layers, which are used up.
    #[track_caller]
    pub fn build(&self, plan: &[Panel], base: &[BRepBody], wall: &[BRepBody]) -> Result<Fitted> {
        let mut cutter = self.cutter(base, wall)?;
        let cut_by = cutter.as_ref().map_or("wall", |cutter| cutter.made_of);
        let mut panels = Fitted { bodies: Vec::new(), corners: Vec::new(), cut_by, faults: Vec::new() };
        let done = self.build_all(plan, &mut cutter, &mut panels);
        if let Some(Cutter { body, used_up: false, .. }) = &cutter {
            // Only after an error. The copies would stay and lie in the sign twice.
            attempt(delete_if_valid(body))?;
        }
        done?;
        let built = panels.bodies.len();
        if built != plan.len() {
            panels.faults.push(format!("panel body count {built} != panel count {}", plan.len()));
        }
        match panels.faults.is_empty() {
            true => Ok(panels),
            false => Err(Stop::runtime(format!("polycarb panels FAILED: {}", panels.faults.join("; ")))),
        }
    }

    /// Joins the copies. None without copies: then the panels stay as they are in the plan.
    #[track_caller]
    fn cutter(&self, base: &[BRepBody], wall: &[BRepBody]) -> Result<Option<Cutter>> {
        let copies: Vec<BRepBody> = base.iter().chain(wall).cloned().collect();
        let Some((body, others)) = copies.split_first() else { return Ok(None) };
        if !others.is_empty() {
            combine(self.component, body, others, FeatureOperations::JoinFeatureOperation, false)?;
        }
        body.set_name("panels_cut_tool")?;
        let made_of = match (base.is_empty(), wall.is_empty()) {
            (false, false) => "holder+wall",
            (false, true) => "holder",
            _ => "wall",
        };
        Ok(Some(Cutter { body: body.clone(), made_of, used_up: false }))
    }

    #[track_caller]
    fn build_all(&self, plan: &[Panel], cutter: &mut Option<Cutter>, panels: &mut Fitted) -> Result<()> {
        for (index, panel) in plan.iter().enumerate() {
            let mut body = self.whole(panel)?;
            if let Some(cutter) = cutter {
                match self.cut(body, &panel.id, cutter, index + 1 == plan.len())? {
                    Cut::Done(cut, corners) => {
                        body = cut;
                        if corners > 0 {
                            panels.corners.push((panel.id.clone(), corners));
                        }
                    }
                    Cut::Lost(why) => {
                        panels.faults.push(why);
                        continue;
                    }
                }
            }
            self.finish(&body, &panel.id, &mut panels.faults)?;
            panels.bodies.push(body);
        }
        Ok(())
    }

    /// The panel as in the plan, only smaller by the gap.
    #[track_caller]
    fn whole(&self, panel: &Panel) -> Result<BRepBody> {
        let (id, Span { back, front }) = (&panel.id, self.place);
        let corners = with_gap(&untangled(&panel.outline), self.gap);
        let name = format!("05_panel_{id}");
        let board = Board::new(self.component, &name, back, front - back)?;
        board.piece(&name, &corners, &format!("panel_{id}"), &format!("panel {id}"))
    }

    /// Cuts the panels base and the wall out of a panel. Corners that fall off are removed.
    #[track_caller]
    fn cut(&self, body: BRepBody, id: &str, cutter: &mut Cutter, last: bool) -> Result<Cut> {
        let (tool, made_of) = (std::slice::from_ref(&cutter.body), cutter.made_of);
        if let Err(stop) = combine(self.component, &body, tool, FeatureOperations::CutFeatureOperation, !last) {
            let text = format!("panel {id}: {made_of} cut FAILED: {}", stop.text);
            return Err(if stop.missing { stop } else { Stop::runtime(text) });
        }
        cutter.used_up = last;

        let name = format!("panel_{id}");
        let mut pieces = lumps(self.component, &name)?;
        if pieces.len() <= 1 {
            return Ok(match pieces.pop() {
                Some(piece) => Cut::Done(piece, 0),
                None => Cut::Lost(format!("panel {id}: vanished after {made_of} cut")),
            });
        }
        // The original measures every piece three times: to sort them, to compare them, and for its messages.
        let pieces: Vec<BRepBody> = by_volume(pieces)?.into_iter().map(|(_, piece)| piece).collect();
        let largest = pieces[0].volume()? * 1000.0;
        let others = volumes(&pieces[1..])?;
        let all = volumes(&pieces)?;
        let real: Vec<f64> = others.into_iter().filter(|volume| !is_offcut(*volume, largest)).collect();
        if !real.is_empty() {
            return Ok(Cut::Lost(format!(
                "panel {id}: {made_of} cut BISECTED it into {} substantial pieces (largest {largest:.0} mm^3, others {} \
                 mm^3) — real design conflict, resolve the panel/{made_of} overlap",
                real.len() + 1,
                whole_numbers(&real)
            )));
        }
        if let Some(piece) = keep_only(self.component, &name, &pieces[0])? {
            return Ok(Cut::Done(piece, pieces.len() - 1));
        }
        let mut names = Vec::new();
        for body in self.component.b_rep_bodies()?.items()? {
            names.push(format!("'{}'", body.name()?));
        }
        Ok(Cut::Lost(format!(
            "panel {id}: vanished during {made_of} sliver cleanup (lump volumes {} mm^3, largest {largest:.0}; bodies now \
             [{}])",
            whole_numbers(&all),
            names.join(", ")
        )))
    }

    /// Lets one see through the panel and looks at whether it is right.
    #[track_caller]
    fn finish(&self, body: &BRepBody, id: &str, faults: &mut Vec<String>) -> Result<()> {
        body.set_opacity(self.opacity)?;
        if !is_sound(body)? {
            faults.push(format!("panel {id}: body invalid or non-solid"));
        }
        let front = body.bounding_box()?.max_point()?.z()? * 10.0;
        if (front - self.place.front).abs() > 0.5 {
            let flush = text(self.place.front);
            faults.push(format!("panel {id}: top {front:.2} mm != flush plane {flush} mm"));
        }
        Ok(())
    }
}

/// Stops at an opacity that is not above 0 and up to 1.
pub fn check_opacity(opacity: f64) -> Result<()> {
    match 0.0 < opacity && opacity <= 1.0 {
        true => Ok(()),
        false => Err(Stop::value(format!("panel_opacity must be in (0, 1], got {}", text(opacity)))),
    }
}

fn delete_if_valid(body: &BRepBody) -> Result<()> {
    if body.is_valid()? {
        body.delete_me()?;
    }
    Ok(())
}

/// The volumes of some bodies in cubic millimetres.
#[track_caller]
fn volumes(bodies: &[BRepBody]) -> Result<Vec<f64>> {
    let mut volumes = Vec::new();
    for body in bodies {
        volumes.push(body.volume()? * 1000.0);
    }
    Ok(volumes)
}

/// Whether a piece is only a corner that the cut took off a panel, given the volume of the panel in mm³. The wall takes
/// off such corners, of about 1000 mm³, where the outline has a notch (P4 and P11).
fn is_offcut(volume: f64, of: f64) -> bool {
    volume < 0.01 * of || volume < 500.0
}

/// A list as Python prints it, rounded to whole numbers.
fn whole_numbers(numbers: &[f64]) -> String {
    let numbers: Vec<String> = numbers.iter().map(|number| format!("{number:.0}")).collect();
    format!("[{}]", numbers.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_is_an_offcut_and_a_second_half_is_not() {
        // P3, the smallest panel, has 116939 mm² and is 6.35 mm thick.
        let panel = 116_939.0 * 6.35;
        assert!(is_offcut(1000.0, panel) && !is_offcut(10_000.0, panel));
        assert!(is_offcut(499.0, 1000.0));
    }

    #[test]
    fn a_panel_must_stay_on_its_rebate() {
        let came = Came { strip_width_in: 1.5, rebate_width_in: 0.375 };
        assert!(came.check_gap(0.5).is_ok());
        assert!(came.check_gap(-0.1).unwrap_err().text.starts_with("panel_seat_clearance_mm must be >= 0"));
        assert!(
            came.check_gap(10.0).unwrap_err().text.starts_with("panel_seat_clearance_mm 10.0 mm >= ledge width 9.5")
        );
        let narrow = Came { strip_width_in: 0.75, ..came };
        assert!(narrow.check_gap(0.5).unwrap_err().text.starts_with("panel seat: came center land <= 0 (strip 19.05"));
    }
}
