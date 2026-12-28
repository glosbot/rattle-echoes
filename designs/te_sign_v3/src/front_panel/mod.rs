// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The panels: 11 pieces of 1/4" polycarbonate that spread the light, one for each field between the strips of the panels
//! base. They lie in its rebates and end in the flush plane. The top screws go through some of them.
//!
//! - `fitting`: the panels, cut with the panels base and the wall
//! - `outline`: the shape of a panel, worked out without a body

mod fitting;
mod outline;

use fitting::{Came, Fitting, check_opacity};

use crate::body::Built;
use crate::holes::Holes;
use crate::model::{Layer, bodies_of};
use crate::parameters::Parts;
use crate::screws::{CLEARANCE, Screws};
use crate::sign::Sign;
use crate::stack::Span;
use cad::python::Value;
use cad::*;

/// Builds the panels in a layer, which is given as it stands in the sign and by itself. They are cut with the panels base
/// and with the wall, as far as these are among the layers `behind` it.
pub fn build(
    (layer, component): (&Occurrence, &Component),
    sign: &Sign,
    parts: &Parts,
    outside: &dyn Outside,
    behind: &[Layer],
) -> Result<Built> {
    let base = copies(layer, &without_splices(bodies_of(behind, "panels_base").unwrap_or_default())?)?;
    let wall = copies(layer, bodies_of(behind, "outer_wall").unwrap_or_default())?;
    check_opacity(parts.panel_opacity)?;
    let plan = sign.plan.panels()?;
    if plan.is_empty() {
        return Err(Stop::new("NotImplementedError", "a sign without panels in its plan is not written in Rattle"));
    }
    let place = sign.wall.rebate(parts.pb_poly_thickness_mm)?;
    let gap = parts.panel_seat_clearance_mm;
    let came = Came { strip_width_in: parts.pb_strip_width_in, rebate_width_in: parts.pb_rebate_width_in };
    came.check_gap(gap)?;
    let fitted = Fitting { component, place, gap, opacity: parts.panel_opacity }.build(&plan, &base, &wall)?;
    let mut touched = 0;
    if parts.panel_f1_clearance {
        touched = let_screws_through(component, &fitted.bodies, place, &screws(sign, parts, outside)?)?;
    }
    let mut facts = fitted.facts(&plan, came, gap, [!base.is_empty(), !wall.is_empty()]);
    facts.push(("f1_clearance_touched", Value::Int(touched)));
    facts.extend(place.facts());
    Ok(Built { bodies: fitted.bodies, span: place, facts })
}

/// Copies bodies into the component of the panels, to cut the panels with them.
fn copies(layer: &Occurrence, bodies: &[BRepBody]) -> Result<Vec<BRepBody>> {
    bodies.iter().map(|body| body.copy_to_component(layer)).collect()
}

/// The panels base alone. Its splices lie below the panels and are not needed.
fn without_splices(base: &[BRepBody]) -> Result<Vec<BRepBody>> {
    let mut halves = Vec::new();
    for body in base {
        if ["panels_base_A", "panels_base_B", "panels_base"].contains(&body.name()?.as_str()) {
            halves.push(body.clone());
        }
    }
    if halves.is_empty() {
        halves.extend(base.first().cloned());
    }
    Ok(halves)
}

/// Where the top screws go through. A fault of the original: the panels are not told which seam was chosen and always take
/// the custom one. With another seam the screws of the other layers stand at other places.
fn screws(sign: &Sign, parts: &Parts, outside: &dyn Outside) -> Result<Screws> {
    const TAKEN: &str = "custom";
    if parts.seam_mode == TAKEN { sign.screws() } else { Sign::read(outside, sign.size, TAKEN, sign.wall)?.screws() }
}

/// Holes for the top screws where they go through a panel. Most go beside the panels; then nothing is cut, which is right
/// too. Gives how many panels have a hole now.
fn let_screws_through(component: &Component, bodies: &[BRepBody], place: Span, screws: &Screws) -> Result<i64> {
    let places = screws.top.concat();
    if places.is_empty() || bodies.is_empty() {
        return Ok(0);
    }
    let Span { back, front } = place;
    let (name, what) = ("05_panel_f1_clearance", "panel F1 clearance holes");
    let holes = Holes { name, what, z: front, diameter: CLEARANCE, depth: -((front - back) + 1.0) };
    let areas = holes.draw(name, component, &places)?;
    // A panel with a hole has more faces than before.
    let faces = |body: &BRepBody| body.faces()?.count();
    let before = bodies.iter().map(faces).collect::<Result<Vec<_>>>()?;
    holes.cut_drawn(component, &areas, bodies)?;
    let mut touched = 0;
    for (body, before) in bodies.iter().zip(before) {
        let more = body.is_valid().and_then(|valid| Ok(valid && faces(body)? > before));
        touched += i64::from(attempt(more)? == Some(true));
    }
    Ok(touched)
}
