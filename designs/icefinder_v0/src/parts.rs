// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Puts bodies into components of the document.

use crate::flat::{Span, Xy, without_repeats};
use crate::solids::{Bench, failed, height};
use cad::*;

/// Two points of an outline that are nearer than this are one.
const SAME_POINT: f64 = 1e-4;

/// A new component with a name. Gives the place where it stands.
#[track_caller]
pub fn new_component(parent: &Component, name: &str) -> Result<Occurrence> {
    let occurrence = parent.occurrences()?.add_new_component(&unmoved()?)?;
    occurrence.component()?.set_name(name)?;
    Ok(occurrence)
}

/// Puts temporary bodies into a component, all in one step of the history.
#[track_caller]
pub fn add_bodies(component: &Component, bodies: &[BRepBody], name: &str) -> Result<Vec<BRepBody>> {
    let step = component.features()?.base_features()?.add()?;
    step.set_name(name)?;
    step.start_edit()?;
    let mut added = Ok(());
    for body in bodies {
        added = component.b_rep_bodies().and_then(|all| all.add(body, Some(&step))).map(drop);
        if added.is_err() {
            break;
        }
    }
    step.finish_edit()?;
    added?;
    let count = step.bodies()?.count()?;
    let there: Vec<BRepBody> = (0..count).map(|i| step.bodies()?.item(i)).collect::<Result<_>>()?;
    if there.len() != bodies.len() {
        let text = format!("base feature {name} holds {} bodies, expected {}", there.len(), bodies.len());
        return Err(failed(text));
    }
    Ok(there)
}

/// Puts one temporary body into a component, all with the same name: the step, the body and what shows it.
#[track_caller]
pub fn add_body(component: &Component, body: &BRepBody, name: &str) -> Result<BRepBody> {
    let added = add_bodies(component, std::slice::from_ref(body), name)?;
    let body = added.into_iter().next().ok_or_else(|| failed(format!("base feature {name} is empty")))?;
    body.set_name(name)?;
    Ok(body)
}

/// A plate with any outline, drawn on a plane of its own and extruded.
#[track_caller]
pub fn plate(component: &Component, outline: &[Xy], z: Span, name: &str) -> Result<BRepBody> {
    let input = component.construction_planes()?.create_input()?;
    input.set_by_offset(&component.x_y_construction_plane()?, &real(mm(z[0]))?)?;
    let plane = component.construction_planes()?.add(&input)?;
    plane.set_name(&format!("{name} plane"))?;
    let sketch = component.sketches()?.add(&plane)?;
    sketch.set_name(&format!("{name} sketch"))?;
    draw(&sketch, outline, z[0], name)?;

    let profiles = sketch.profiles()?.count()?;
    if profiles != 1 {
        return Err(failed(format!("{name}: sketch gave {profiles} profiles, expected 1")));
    }
    let extrusions = component.features()?.extrude_features()?;
    let input = extrusions.create_input(&sketch.profiles()?.item(0)?, FeatureOperations::NewBodyFeatureOperation)?;
    input.set_distance_extent(false, &real((z[1] - z[0]) / 10.0)?)?;
    let extrusion = component.features()?.extrude_features()?.add(&input)?;
    extrusion.set_name(&format!("{name} extrude"))?;
    let bodies = extrusion.bodies()?.count()?;
    if bodies != 1 {
        return Err(failed(format!("{name}: extrude gave {bodies} bodies")));
    }
    let body = extrusion.bodies()?.item(0)?;
    let reached = height(&body)?;
    if (reached[0] - z[0]).abs() > 1e-3 || (reached[1] - z[1]).abs() > 1e-3 {
        return Err(failed(format!(
            "{name}: extrude Z span {:.4}..{:.4} != {:.4}..{:.4} (direction?)",
            reached[0], reached[1], z[0], z[1]
        )));
    }
    body.set_name(name)?;
    Ok(body)
}

/// One closed line through all points.
#[track_caller]
fn draw(sketch: &Sketch, outline: &[Xy], z: f64, name: &str) -> Result<()> {
    sketch.set_is_compute_deferred(true)?;
    let points = without_repeats(outline, SAME_POINT);
    if points.len() < 3 {
        return Err(failed(format!("{name}: polygon has < 3 distinct points")));
    }
    let points: Vec<Point3D> = points
        .iter()
        .map(|[x, y]| sketch.model_to_sketch_space(&point(mm(*x), mm(*y), mm(z))))
        .collect::<Result<_>>()?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    let mut line = lines.add_by_two_points(&points[0], &points[1])?;
    let first = line.clone();
    for end in &points[2..] {
        line = lines.add_by_two_points(&line.end_sketch_point()?, end)?;
    }
    lines.add_by_two_points(&line.end_sketch_point()?, &first.start_sketch_point()?)?;
    sketch.set_is_compute_deferred(false)
}

/// Such a plate as a body without history. What drew it goes again.
#[track_caller]
pub fn prism(bench: &Bench, component: &Component, outline: &[Xy], z: Span, name: &str) -> Result<BRepBody> {
    let copy = bench.copy(&plate(component, outline, z, name)?)?;
    let extrusion = component.features()?.extrude_features()?.item_by_name(&format!("{name} extrude"))?;
    let sketch = component.sketches()?.item_by_name(&format!("{name} sketch"))?;
    let plane = component.construction_planes()?.item_by_name(&format!("{name} plane"))?;
    if let Some(extrusion) = extrusion {
        extrusion.delete_me()?;
    }
    if let Some(sketch) = sketch {
        sketch.delete_me()?;
    }
    if let Some(plane) = plane {
        plane.delete_me()?;
    }
    Ok(copy)
}
