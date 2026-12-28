// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The shell for two boards.
//!
//! The openings of the base for its wired switches and its USB board are closed. Then the windows for the new switches are
//! cut, open to the rear, so that the boards go in from there.

use super::{TwoBoards, coax};
use crate::base::Base;
use crate::changes::{Change, Overlap, without_button_field};
use crate::contract::Entry;
use crate::flat::{Ray, both_sides, polar};
use crate::shapes::Shape;
use cad::{Result, Stop};

/// All changes in their order.
pub fn changes(base: &Base, plan: &TwoBoards, overlap: Overlap) -> Result<Vec<Change>> {
    let Overlap { margin, .. } = overlap;
    let mut changes = vec![without_button_field(base, margin)?];
    changes.push(without_slide_opening(base, margin)?);
    changes.push(without_usb_recess(base, margin)?);
    changes.push(window(base, plan, "mode", margin)?);
    changes.push(window(base, plan, "slide", margin)?);
    changes.extend(moved_screw(base, plan, margin)?);
    changes.extend(diffuser_seats(plan)?);
    changes.push(coax::groove_in_bore(&plan.wifi));
    changes.push(microphone_pocket(plan)?);
    changes.push(usb_pocket(base, plan, margin)?);
    changes.push(usb_opening(base, plan)?);
    Ok(changes)
}

/// Closes the wall where the wired power switch was. In the base it ended at Z 5.60 there.
fn without_slide_opening(base: &Base, margin: f64) -> Result<Change> {
    let wall = wall(base, TwoBoards::switch_ray("slide")?, 6.0, 5.6 + margin)?;
    Ok(Change::add("fill the base slide opening 265.6", wall))
}

/// Closes the wall where the USB board looked out.
fn without_usb_recess(base: &Base, margin: f64) -> Result<Change> {
    let opening = base.extra("shell_usb_opening")?;
    let (half, top) = (opening.number("s_half")? + margin, opening.number("z.1")? + margin);
    Ok(Change::add("fill the base USB recess 150", wall(base, TwoBoards::usb_ray(), half, top)?))
}

/// A piece of the plain wall from its rear end up to a height.
fn wall(base: &Base, ray: Ray, half: f64, top: f64) -> Result<Shape> {
    let r = [base.bore - 1.0, base.outer + 1.0];
    Shape::block_within(ray, r, both_sides(half), [base.shell_rear, top], Some([base.bore, base.outer]))
}

/// The window through which a switch looks out. Its upper end keeps the board from lifting.
fn window(base: &Base, plan: &TwoBoards, switch: &str, margin: f64) -> Result<Change> {
    let window = plan.at("windows")?.at(switch)?;
    let r = [base.bore - 1.5, base.outer + 2.5];
    let z = [base.shell_rear - margin, window.number("z.1")?];
    let piece = Shape::block(TwoBoards::switch_ray(switch)?, r, both_sides(window.number("half")?), z)?;
    Ok(Change::remove(format!("{switch} window (rear-open)"), piece))
}

/// The screw of the Lid that moves away from the GNSS antenna: its old hole is filled and a new one with the same
/// profile is made, a lead-in at 45° and then the narrow hole into which the screw cuts its thread.
fn moved_screw(base: &Base, plan: &TwoBoards, margin: f64) -> Result<[Change; 2]> {
    let screws = plan.at("lid_screws")?;
    let away = screws.number("R")?;
    let (old, new) = (screws.number("moved.from_deg")?, screws.number("moved.to_deg")?);
    let profile = screws.list("shell")?;
    let (lead_in, hole) = (step(&profile, "cone")?, step(&profile, "cyl")?);
    let (wide, [low, high]) = (lead_in.number("r")?, lead_in.span("z")?);
    let end = hole.number("z.1")?;

    let fill = Shape::post(polar(away, old), wide + 0.02, [base.shell_rear, end + 0.2]);
    let at = polar(away, new);
    let radius = [wide + margin, wide - (high - low)];
    let hole = Shape::joined(vec![
        Shape::Funnel { at, radius, z: [base.shell_rear - margin, high] },
        Shape::post(at, hole.number("r")?, [high - 0.01, end]),
    ])?;
    Ok([Change::add(format!("fill shell pilot {old:.1}"), fill), Change::remove(format!("shell pilot {new:.1}"), hole)])
}

/// The first part of a hole's profile that is of this kind.
fn step<'a>(profile: &[Entry<'a>], kind: &str) -> Result<Entry<'a>> {
    for step in profile {
        if step.text("kind")? == kind {
            return Ok(*step);
        }
    }
    Err(Stop::new("IndexError", "list index out of range"))
}

/// Where the three shoulders of the diffuser lie against the shell, each with the hole for its M2 insert.
fn diffuser_seats(plan: &TwoBoards) -> Result<Vec<Change>> {
    let diffuser = plan.at("optics.diffuser")?;
    let (seat, support) = (diffuser.at("locators.shell_slot")?, diffuser.at("support")?);
    let away = support.number("screw_R")?;
    let mut changes = Vec::new();
    for degrees in diffuser.numbers("locators.deg")? {
        let s = both_sides(seat.number("w")? / 2.0);
        let pocket = Shape::block(Ray::at(degrees), seat.span("R")?, s, seat.span("z")?)?;
        let hole = Shape::post(polar(away, degrees), support.number("pilot_d")? / 2.0, support.span("pilot_z")?);
        changes.push(Change::remove(format!("diffuser shoulder pocket {degrees:.0}"), pocket));
        changes.push(Change::remove(format!("diffuser M2 pilot {degrees:.0}"), hole));
    }
    Ok(changes)
}

/// Room for the microphone beside the window of the power switch.
fn microphone_pocket(plan: &TwoBoards) -> Result<Change> {
    let pocket = plan.at("mic_pocket")?;
    let place = pocket.at("pocket_rs")?;
    let ray = Ray::at(place.number("deg")?);
    let piece = Shape::block(ray, place.span("r")?, place.span("s")?, pocket.span("pocket_z")?)?;
    Ok(Change::remove("mic pocket at the slide window", piece))
}

/// Room for the USB socket. A thin skin stays outside.
fn usb_pocket(base: &Base, plan: &TwoBoards, margin: f64) -> Result<Change> {
    let pocket = plan.usb_pocket()?;
    let z = [base.shell_rear - margin, pocket.top];
    let inner = base.bore - 1.5;
    let ray = TwoBoards::usb_ray();
    let piece = Shape::joined(vec![
        Shape::block(ray, [inner, pocket.wide_to], both_sides(pocket.half_wide), z)?,
        Shape::block(ray, [inner, pocket.narrow_to], both_sides(pocket.half_narrow), z)?,
    ])?;
    Ok(Change::remove("USB pocket (rear-open)", piece))
}

/// The opening for the plug in that skin, round at both ends.
fn usb_opening(base: &Base, plan: &TwoBoards) -> Result<Change> {
    let usb = plan.at("usb")?;
    let z = usb.span("aperture.z")?;
    let radius = 0.5 * usb.number("aperture.h")?;
    let half = 0.5 * usb.number("aperture.w")? - radius;
    let ray = TwoBoards::usb_ray();
    let r = [usb.number("skin_R.0")? - 0.3, base.outer + 1.0];
    let end = |s: f64| Shape::Bore { ray, r, s, z: 0.5 * (z[0] + z[1]), radius };
    let piece = Shape::joined(vec![Shape::block(ray, r, both_sides(half), z)?, end(-half), end(half)])?;
    Ok(Change::remove("USB plug aperture in the skin", piece))
}
