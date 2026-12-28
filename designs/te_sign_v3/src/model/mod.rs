// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Builds the layers of the sign one after another and checks each.
//!
//! - `layers`: one layer after the other, each in a component of its own
//! - `map`: whether the drawing of the strokes came out as large as the sign
//! - `facts`: what is told about a layer besides its bodies
//! - `stamp`: the mark on a finished sign: with which settings it was built, and what its layers are

mod facts;
mod layers;
mod map;
mod stamp;

pub use layers::{Layer, bodies_of};

use crate::artwork::Size;
use crate::parameters::{BuildBook, Parts, schema};
use crate::plan::FILE;
use crate::poses::{LivePose, find};
use crate::screws::Widths;
use crate::sign::Sign;
use crate::sign_map::{Notes, draw};
use crate::stack::{WallLayers, check_top_design};
use crate::{back_panel, front_panel, latch_guides, outer_wall, panels_base, ribs, top_design};
use cad::shared::Build;
use cad::*;
use io::sha256;
use layers::{Apart, Layers};
use stamp::or_log;

/// The design, as a program lists and builds it.
pub const TE_SIGN_V3: Model = Model { id: "te_sign_v3", schema: Some(schema), build };

/// The component of the whole sign.
const SIGN: &str = "TE_Sign_v3";

/// The version of the original that this design is. It is a part of the mark on a finished sign.
const VERSION: &str = "te_sign_v3_build_v5.0_2026-07-17_threequarter_birch";

fn build(root: &Component, settings: &Settings, outside: &dyn Outside) -> Result<()> {
    let (parts, pose, book) = (Parts::read(settings)?, LivePose::read(settings)?, BuildBook::read(settings)?);
    if book.build_book {
        return Err(Stop::new("NotImplementedError", "te_sign_v3: the build book is not written in Rattle"));
    }
    let mut build = Build::open(root)?;
    build.clear()?;
    if pose.pose_only {
        return only_pose(&build, &pose);
    }
    let mark = mark(settings, outside)?;
    match assemble(&mut build, &parts, &pose, &mark, outside) {
        Ok(true) => Ok(()),
        Ok(false) => Err(gave_false()),
        Err(stop) if stop.missing => Err(stop),
        Err(stop) => {
            build.app.log(&format!("Model Build Failed: {}", stop.last_line()))?;
            Err(gave_false())
        }
    }
}

/// The original catches every error, logs it and says `False`. So the reason is in the log and not in the end.
fn gave_false() -> Stop {
    Stop::new("build_artifact returned False", "")
}

/// Moves the layers of the sign that is there.
#[track_caller]
fn only_pose(build: &Build, pose: &LivePose) -> Result<()> {
    let app = &build.app;
    let moved = || {
        let Some((_, artifact)) = find(&build.root, SIGN)? else {
            return Err(Stop::runtime("no existing TE Sign build to pose — generate first"));
        };
        let moved = pose.apply(app, &artifact)?;
        attempt(app.active_viewport().and_then(|view| view.refresh()))?;
        Ok(moved)
    };
    match moved() {
        Ok(moved) => app.log(&format!(
            "VERIFY:{{\"pass\": true, \"pose_only\": true, \"preset\": \"{}\", \"layers_posed\": {moved}, \"errors\": []}}",
            pose.pose_preset
        )),
        Err(stop) if !stop.missing => {
            app.log(&format!("Pose-only failed: {}", stop.last_line()))?;
            app.log("VERIFY:{\"pass\": false, \"pose_only\": true, \"errors\": [\"pose_only exception\"]}")?;
            Err(gave_false())
        }
        Err(stop) => Err(stop),
    }
}

/// What tells a sign from one that was built with other settings, or from another plan: a SHA-256 of all of them.
fn mark(settings: &Settings, outside: &dyn Outside) -> Result<String> {
    let mut all = format!("{VERSION}\0{}", stamp::of_bodies(schema(), settings)?);
    // Without the plan nothing can be built, and that is told there and not here.
    if let Some(plan) = attempt(outside.sha256(FILE))? {
        all.push('\0');
        all.push_str(&plan);
    }
    Ok(sha256(all.as_bytes()))
}

/// Builds everything that is switched on, and says whether all of it is right.
fn assemble(build: &mut Build, parts: &Parts, pose: &LivePose, mark: &str, outside: &dyn Outside) -> Result<bool> {
    let whole = build.start(SIGN)?;
    let app = &build.app;
    let size =
        Size::of_feet_and_inches((parts.width_feet, parts.width_inches), (parts.height_feet, parts.height_inches))?;
    app.log(&format!("Model: TE Sign GT {:.2} x {:.2} mm", size.width, size.height))?;
    let mut faults = Vec::new();
    if parts.enable_sign {
        let notes = Notes { size: parts.enable_gt_annotations, page: parts.enable_build_book };
        faults = map::check(&draw(&whole, size, notes)?, size)?;
        app.log("Model: Sign map built.")?;
    }

    let wall = WallLayers::new(parts.wall_layer_count)?;
    let sign = Sign::read(outside, size, &parts.seam_mode, wall)?;
    let layers = build_layers(app, &whole, &sign, parts, outside)?;
    faults.extend(layers.faults);
    faults.extend(not_flush(&layers.done, wall));

    let mut shown = "none";
    if !layers.done.is_empty() {
        let Some(occurrence) = &build.artifact else {
            // The document takes no components, so that the layers stand in the root.
            return Err(Stop::new("AttributeError", "'NoneType' object has no attribute 'childOccurrences'"));
        };
        pose.apply(app, occurrence)?;
        shown = &pose.pose_preset;
    }
    app.log(&verified(layers.done.len(), shown, &faults))?;
    if faults.is_empty() && !layers.done.is_empty() {
        stamp::write(app, &whole, mark, &layers.done)?;
    }
    or_log(app, "Model: viewport fit skipped", app.active_viewport().and_then(|view| view.fit()))?;
    build.finish()?;
    Ok(faults.is_empty())
}

/// Builds the layers that are switched on, from the back to the front.
fn build_layers(
    app: &Application,
    whole: &Component,
    sign: &Sign,
    parts: &Parts,
    outside: &dyn Outside,
) -> Result<Layers> {
    if parts.enable_back_panel || parts.enable_top_design || parts.enable_panels_base {
        check_screws(sign, parts)?;
    }
    let top_back = back_of_top_design(parts, sign.wall)?;
    let top_front = top_back + check_top_design(parts.top_design_thickness_mm)?;

    let mut layers = Layers::default();
    if parts.enable_back_panel {
        let halves = Apart::Named(&["BP_A", "BP_B"]);
        layers.add(app, whole, "back_panel", halves, |_, own, _| back_panel::build(own, sign, parts))?;
    }
    if parts.enable_ribs {
        layers.add(app, whole, "ribs", Apart::None, |_, own, _| ribs::build(own, sign, parts))?;
    }
    if parts.enable_outer_wall {
        // The border of the panels base must fit into the groove; so with a base its own width of the groove does not count.
        let own_width = parts.wall_groove_width_mm;
        let seat = parts.pb_border_width_mm + parts.pb_fit_clearance_mm;
        let groove = if parts.enable_panels_base { seat } else { own_width };
        let boards = Apart::Like("wall_");
        layers.add(app, whole, "outer_wall", boards, |_, own, _| outer_wall::build(own, sign, parts, groove))?;
    }
    if parts.enable_panels_base {
        let halves = Apart::Named(&["panels_base_A", "panels_base_B"]);
        layers.add(app, whole, "panels_base", halves, |_, own, _| panels_base::build(own, sign, parts))?;
    }
    if parts.enable_front_panel {
        let panels = Apart::Like("panel_P");
        layers.add(app, whole, "front_panel", panels, |place, own, behind| {
            front_panel::build((place, own), sign, parts, outside, behind)
        })?;
    }
    if parts.enable_top_design {
        let halves = Apart::Named(&["top_design_A", "top_design_B"]);
        layers.add(app, whole, "top_design", halves, |_, own, _| top_design::build(own, sign, parts, top_back))?;
    }
    if parts.enable_latch_guides {
        layers.add(app, whole, "latch_guides", Apart::None, |_, own, _| {
            latch_guides::build(own, sign, parts.latch_count, top_front)
        })?;
    }
    Ok(layers)
}

/// The wall, the panels base and the panels must end in one plane, because the top design is glued on it. Gives a line of
/// text for each that does not.
fn not_flush(layers: &[Layer], wall: WallLayers) -> Vec<String> {
    let (flush, boards) = (wall.flush(), wall.count());
    let ends_there = |layer: &&Layer| ["outer_wall", "panels_base", "front_panel"].contains(&layer.id.as_str());
    let breach = |layer: &Layer| {
        let (id, front) = (&layer.id, layer.span.front);
        ((front - flush).abs() > 0.01).then(|| {
            format!("{id}: top z {front:.3} mm != flush plane {flush:.3} mm for n={boards} (cross-layer flush breach)")
        })
    };
    layers.iter().filter(ends_there).filter_map(breach).collect()
}

/// Where the top design begins: on the flush plane. Without a panels base it lies on the panels, which then stand proud.
/// The original counts five boards in that case, however many there are.
fn back_of_top_design(parts: &Parts, wall: WallLayers) -> Result<f64> {
    if parts.enable_panels_base {
        return Ok(wall.flush());
    }
    let five = WallLayers::default();
    match parts.enable_front_panel {
        true => five.front_panel_top(parts.front_panel_thickness_mm),
        false => Ok(five.flush()),
    }
}

fn check_screws(sign: &Sign, parts: &Parts) -> Result<()> {
    if !sign.wall.have_groove() {
        return Err(Stop::value("place_fasteners: fasteners need n >= 2 wall layers"));
    }
    sign.check_screws(&Widths {
        head: parts.screw_head_cb_dia_mm,
        border: parts.pb_border_width_mm,
        play: parts.pb_fit_clearance_mm,
        polycarbonate: parts.pb_poly_thickness_mm,
        top_design: parts.top_design_thickness_mm,
    })
}

/// The line about the whole build.
fn verified(layers: usize, pose: &str, faults: &[String]) -> String {
    let pass = faults.is_empty();
    let faults: Vec<String> = faults.iter().map(|fault| format!("'{fault}'")).collect();
    let faults = faults.join(", ");
    format!("VERIFY:{{\"pass\": {pass}, \"layers_built\": {layers}, \"pose\": \"{pose}\", \"errors\": [{faults}]}}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_line_names_every_fault() {
        assert_eq!(
            verified(7, "Assembled", &[]),
            "VERIFY:{\"pass\": true, \"layers_built\": 7, \"pose\": \"Assembled\", \"errors\": []}"
        );
        let faults = ["ribs: missing or non-solid body".to_string(), "map: bottom-left not at origin".to_string()];
        assert_eq!(
            verified(5, "none", &faults),
            "VERIFY:{\"pass\": false, \"layers_built\": 5, \"pose\": \"none\", \
             \"errors\": ['ribs: missing or non-solid body', 'map: bottom-left not at origin']}"
        );
    }
}
