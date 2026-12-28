// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The back panel: 3/4" plywood in the shape of the sign, on which the lights are mounted.
//!
//! The sign is wider than a sheet of plywood; so the panel is cut on the seam. Plates on its rear hold the halves together.
//! Everything that is mounted on it has its place cut in: the lights, the dowels of the wall, the screws of the base, and a
//! drawing of the panels.
//!
//! - `pieces`: the panel in one piece, or in the two halves that the seam leaves
//! - `engraving`: the borders of the panels and the way of each string of lights, as thin lines
//! - `plates`: the plates on the rear that hold the halves together

mod engraving;
mod pieces;
mod plates;

use engraving::Engraving;
use pieces::{Piece, halves, whole};
use plates::Plates;

use crate::body::Built;
use crate::dowels;
use crate::holes::Holes;
use crate::labels::{Etching, Label, labels};
use crate::parameters::Parts;
use crate::plan::Plan;
use crate::plane::{Point, contains};
use crate::screws::{BASE_HEAD_DEPTH, CLEARANCE};
use crate::sign::Sign;
use crate::stack::{BACK_PANEL, BACK_PANEL_THICKNESS};
use crate::walls::GROOVE;
use cad::python::{Value, text};
use cad::*;

/// Builds the panel with all that is cut into it, and its braces.
pub fn build(component: &Component, sign: &Sign, parts: &Parts) -> Result<Built> {
    // The dowels stand here as for a groove of 20.5 mm, whatever the groove of the wall is. A fault of the original: with
    // another border of the panels base or another play the holes of the wall do not lie over these.
    let dowels = if parts.enable_dowel_pockets { sign.dowels(GROOVE)? } else { Default::default() };
    let screws = if parts.enable_screw_holes { sign.screws()?.base } else { Default::default() };
    let mut names = Vec::new();
    if parts.enable_hole_labels {
        for (name, holes) in [("D1", &dowels), ("F2", &screws)] {
            for (holes, half) in holes.iter().zip(&sign.halves) {
                names.extend(labels(name, holes, half)?);
            }
        }
    }

    let pieces =
        if parts.back_panel_split { halves(component, &sign.seam)? } else { vec![whole(component, sign.size)?] };
    let (mut dips, mut pockets, mut holes) = (0, 0, 0);
    if parts.enable_led_dips {
        dips = cut_dips(component, &pieces, &sign.plan, parts)?;
    }
    for piece in &pieces {
        pockets += cut_pockets(component, piece, &dowels.concat())?;
    }
    for piece in &pieces {
        holes += cut_screw_holes(component, piece, &screws.concat(), parts.screw_head_cb_dia_mm)?;
    }
    let (mut lines_cut, mut names_cut) = (Vec::new(), Vec::new());
    if parts.enable_panel_led_engrave {
        let panels: Vec<Vec<Point>> = sign.plan.panels()?.into_iter().map(|panel| panel.outline).collect();
        let lines = Engraving { width: parts.engrave_width_mm, depth: parts.engrave_depth_mm };
        lines_cut = lines.cut(component, &pieces, &panels, &sign.plan.strands()?)?;
    }
    if !names.is_empty() {
        names_cut = etch(component, &pieces, &names, parts)?;
    }

    let mut bodies: Vec<BRepBody> = pieces.iter().map(|piece| piece.body.clone()).collect();
    let mut span = BACK_PANEL;
    let mut facts = vec![("split", Value::Bool(parts.back_panel_split))];
    if parts.back_panel_split {
        bodies.extend(plates(parts).build(component, sign.size, &sign.seam, &parts.seam_mode)?);
        span.back -= parts.back_brace_thickness_mm;
        facts.push(("piece_count", count(pieces.len())));
        facts.push(("brace_count", Value::Int(parts.back_brace_count)));
    }
    facts.extend(span.facts());
    facts.extend([
        ("led_dip_count", count(dips)),
        ("dowel_pocket_count", count(pockets)),
        ("screw_hole_count", count(holes)),
        ("tier2_screw_hole_count", count(screws.concat().len())),
        ("engrave_counts", of_pieces(&pieces, &lines_cut)),
        ("hole_label_counts", of_pieces(&pieces, &names_cut)),
        ("wall_layer_count", Value::Int(sign.wall.count())),
    ]);
    Ok(Built { bodies, span, facts })
}

fn count(things: usize) -> Value {
    Value::Int(things as i64)
}

/// How many things were cut into each piece. Empty when they are switched off.
fn of_pieces(pieces: &[Piece], counts: &[usize]) -> Value {
    Value::Map(pieces.iter().zip(counts).map(|(piece, things)| (piece.name.to_string(), count(*things))).collect())
}

/// The plates on the rear that hold the two halves together.
fn plates(parts: &Parts) -> Plates {
    Plates {
        count: parts.back_brace_count,
        width: parts.back_brace_width_mm,
        thickness: parts.back_brace_thickness_mm,
        span: parts.back_brace_span_mm,
        inset: parts.back_brace_inset_mm,
    }
}

/// A shallow dip at the place of each light, so that nobody has to measure more than 200 places by hand. The lights are
/// where they were drawn; on a sign of another size than the drawn one they do not move with it, a fault of the original.
/// Gives how many dips there are.
fn cut_dips(component: &Component, pieces: &[Piece], plan: &Plan, parts: &Parts) -> Result<usize> {
    let lights: Vec<Point> = plan.strands()?.iter().flat_map(|strand| &strand.lights).map(|light| light.at).collect();
    each_light_in_one_piece(&lights, pieces)?;
    let mut dips = 0;
    for piece in pieces {
        let name = format!("00_{}_led_dips", piece.name);
        let what = format!("{} LED dips", piece.name);
        let (diameter, depth) = (parts.led_dip_diameter_mm, -parts.led_dip_depth_mm);
        dips +=
            cut(component, piece, &lights, Holes { name: &name, what: &what, z: BACK_PANEL.front, diameter, depth })?;
    }
    Ok(dips)
}

fn each_light_in_one_piece(lights: &[Point], pieces: &[Piece]) -> Result<()> {
    let names = |light: Point| -> Vec<&str> {
        pieces.iter().filter(|piece| contains(&piece.outline, light)).map(|piece| piece.name).collect()
    };
    let written = |at: Point| format!("({}, {})", text(at.0), text(at.1));
    let file = "te_sign_v3_ribs_panels.json's LED coordinates";
    let found: Vec<(usize, Vec<&str>)> = lights.iter().map(|light| names(*light)).enumerate().collect();
    let lost: Vec<usize> = found.iter().filter(|(_, names)| names.is_empty()).map(|(index, _)| *index).collect();
    if let Some(first) = lost.first() {
        let (count, at) = (lost.len(), written(lights[*first]));
        return Err(Stop::value(if pieces.len() == 1 {
            format!(
                "{count} LED position(s) fall outside the back panel silhouette entirely (e.g. {at}) -- check {file}"
            )
        } else {
            format!(
                "{count} LED position(s) fall in NEITHER back panel piece (e.g. index {first} at {at}) -- check the seam \
                 split vs. {file}"
            )
        }));
    }
    let double: Vec<&(usize, Vec<&str>)> = found.iter().filter(|(_, names)| names.len() > 1).collect();
    if let Some((index, names)) = double.first() {
        return Err(Stop::value(format!(
            "{} LED position(s) fall in BOTH back panel pieces (e.g. index {index} at {} matches ['{}']) -- the piece \
             polygons overlap, which should be impossible for a valid seam split",
            double.len(),
            written(lights[*index]),
            names.join("', '")
        )));
    }
    Ok(())
}

/// Cuts those of some holes that lie in this piece, and gives how many they are.
fn cut(component: &Component, piece: &Piece, places: &[Point], holes: Holes) -> Result<usize> {
    let here: Vec<Point> = places.iter().filter(|at| contains(&piece.outline, **at)).copied().collect();
    if !here.is_empty() {
        holes.cut(component, &here, std::slice::from_ref(&piece.body))?;
    }
    Ok(here.len())
}

/// Blind holes for the dowels on which the wall is set.
fn cut_pockets(component: &Component, piece: &Piece, dowels: &[Point]) -> Result<usize> {
    let name = format!("00_{}_dowel_pockets", piece.name);
    let what = format!("{} dowel pockets", piece.name);
    let (diameter, depth) = (dowels::DIAMETER, -dowels::POCKET);
    cut(component, piece, dowels, Holes { name: &name, what: &what, z: BACK_PANEL.front, diameter, depth })
}

/// Holes for the base screws, which come from the rear, and recesses for their heads.
fn cut_screw_holes(component: &Component, piece: &Piece, screws: &[Point], head: f64) -> Result<usize> {
    let name = format!("00_{}_screw_holes", piece.name);
    let what = format!("{} screw clearance holes", piece.name);
    let depth = -(BACK_PANEL_THICKNESS + 1.0);
    let holes = Holes { name: &name, what: &what, z: BACK_PANEL.front, diameter: CLEARANCE, depth };
    cut(component, piece, screws, holes)?;
    let name = format!("00_{}_screw_counterbore", piece.name);
    let what = format!("{} screw counterbores", piece.name);
    let recess = Holes { name: &name, what: &what, z: 0.0, diameter: head, depth: BASE_HEAD_DEPTH };
    cut(component, piece, screws, recess)
}

/// Etches the names of the holes beside them. Gives how many there are on each piece.
fn etch(component: &Component, pieces: &[Piece], labels: &[Label], parts: &Parts) -> Result<Vec<usize>> {
    let depth = parts.hole_label_depth_mm;
    if depth >= BACK_PANEL_THICKNESS {
        return Err(Stop::value(format!(
            "hole label etch depth {} mm >= back panel thickness {} mm — would break through",
            text(depth),
            text(BACK_PANEL_THICKNESS)
        )));
    }
    let mut counts = Vec::new();
    for piece in pieces {
        let here: Vec<&Label> = labels.iter().filter(|label| contains(&piece.outline, label.hole)).collect();
        if !here.is_empty() {
            let name = format!("00_{}_hole_labels", piece.name);
            let etching =
                Etching { name: &name, z: BACK_PANEL.front, letters: parts.hole_label_char_mm, depth: -depth };
            etching.cut(component, &here, &piece.body)?;
        }
        counts.push(here.len());
    }
    Ok(counts)
}
