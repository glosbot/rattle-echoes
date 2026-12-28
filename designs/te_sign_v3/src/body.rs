// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The bodies of a layer: made from drawings, combined, cut along the seam and sorted into components
//!.

use crate::layer::{collection, draw, only_profile, open_line, plane_at, polygon, sketch_on};
use crate::plane::Point;
use crate::stack::Span;
use cad::python::Value;
use cad::shared::Extrude;
use cad::*;

/// The one body that an extrusion made, with a new name.
#[track_caller]
pub fn only_body(feature: &ExtrudeFeature, name: &str) -> Result<BRepBody> {
    if feature.bodies()?.count()? != 1 {
        let (feature_name, count) = (feature.name()?, feature.bodies()?.count()?);
        return Err(Stop::runtime(format!("Extrude '{feature_name}' produced {count} bodies, expected 1")));
    }
    let body = feature.bodies()?.item(0)?;
    body.set_name(name)?;
    Ok(body)
}

/// How a prism and its feature are called.
#[derive(Clone, Copy, Debug)]
pub struct Names<'a> {
    /// The feature.
    pub feature: &'a str,
    /// The body.
    pub body: &'a str,
    /// What it is, for a message.
    pub what: &'a str,
}

/// Draws a polygon in an empty sketch, which lies at the height `z`, and makes a body of it.
#[track_caller]
pub fn prism(
    component: &Component,
    sketch: &Sketch,
    corners: &[Point],
    z: f64,
    height: f64,
    names: Names,
) -> Result<BRepBody> {
    draw(sketch, || polygon(sketch, corners, z))?;
    let profile = only_profile(sketch, names.what)?;
    only_body(&component.extrude_mm(&profile, height, Extrude::body(names.feature))?, names.body)
}

/// What a layer gives back.
#[derive(Clone, Debug)]
pub struct Built {
    /// Its bodies.
    pub bodies: Vec<BRepBody>,
    /// Where they should lie in z.
    pub span: Span,
    /// What else is told about the layer, under the names of the original.
    pub facts: Vec<(&'static str, Value)>,
}

/// Changes a body with others: joins them, takes them away, or leaves only what is common.
#[track_caller]
pub fn combine(
    component: &Component,
    body: &BRepBody,
    tools: &[BRepBody],
    operation: FeatureOperations,
    keep_tools: bool,
) -> Result<CombineFeature> {
    let combines = component.features()?.combine_features()?;
    combines.add(&combination(&combines, body, tools, operation, keep_tools)?)
}

/// The same, ready to be added.
#[track_caller]
pub fn combination(
    combines: &CombineFeatures,
    body: &BRepBody,
    tools: &[BRepBody],
    operation: FeatureOperations,
    keep_tools: bool,
) -> Result<CombineFeatureInput> {
    let tools = collection(combines, tools)?;
    let input = combines.create_input(body, &tools)?;
    input.set_operation(operation)?;
    input.set_is_keep_tool_bodies(keep_tools)?;
    input.set_is_new_component(false)?;
    Ok(input)
}

/// Cuts a body in two along the seam, with an upright surface that stands on the line of the seam. Both pieces keep the
/// name of the body, the second one with a number behind it. `tag` starts the names of the sketch and the plane.
#[track_caller]
pub fn split_by_seam(
    component: &Component,
    body: &BRepBody,
    seam: &[Point],
    span: Span,
    tag: &str,
) -> Result<Vec<BRepBody>> {
    let plane = plane_at(component, &format!("{tag}_seam"), span.back)?;
    let sketch = sketch_on(component, &plane, &format!("{tag}_seam_line"))?;
    let lines = draw(&sketch, || open_line(&sketch, seam, span.back))?;
    let surface = upright_surface(component, &lines, span.front - span.back, tag)?;

    let splits = component.features()?.split_body_features()?;
    splits.add(&splits.create_input(body, &surface, true)?)?;
    remove_surface(component, &surface)?;

    let name = body.name()?;
    let mut pieces = Vec::new();
    for piece in component.b_rep_bodies()?.items()? {
        if is_piece_of(&piece, &name)? && piece.is_solid()? {
            pieces.push(piece);
        }
    }
    if pieces.len() != 2 {
        let count = pieces.len();
        return Err(Stop::runtime(format!(
            "{tag}: seam split produced {count} solid piece(s) named off '{name}', expected exactly 2"
        )));
    }
    refuse_strays(component, tag)?;
    Ok(pieces)
}

/// A surface without thickness that stands on some lines.
#[track_caller]
fn upright_surface(component: &Component, lines: &[SketchLine], height: f64, tag: &str) -> Result<BRepBody> {
    let curves = collection(component, lines)?;
    let profile = component.create_open_profile(&curves, Some(false))?;
    let extrudes = component.features()?.extrude_features()?;
    let input = extrudes.create_input(&profile, FeatureOperations::NewBodyFeatureOperation)?;
    attempt(input.set_is_solid(false))?;
    input.set_distance_extent(false, &real(mm(height))?)?;
    let feature = extrudes.add(&input)?;
    if feature.bodies()?.count()? < 1 {
        return Err(Stop::runtime(format!("{tag}: seam surface extrude produced no body")));
    }
    feature.bodies()?.item(0)
}

/// Fusion keeps the surface after the split. Where it cannot be deleted, a feature removes it.
#[track_caller]
fn remove_surface(component: &Component, surface: &BRepBody) -> Result<()> {
    let delete = || if surface.is_valid()? { surface.delete_me().map(|_| ()) } else { Ok(()) };
    if attempt(delete())?.is_none() {
        let remove = || {
            if surface.is_valid()? {
                component.features()?.remove_features()?.add(surface)?;
            }
            Ok(())
        };
        attempt(remove())?;
    }
    Ok(())
}

/// Stops when the split left anything that is no solid.
#[track_caller]
fn refuse_strays(component: &Component, tag: &str) -> Result<()> {
    let mut stray = Vec::new();
    for body in component.b_rep_bodies()?.items()? {
        if !body.is_solid()? || body.volume()? <= 1e-9 {
            stray.push(body.name()?);
        }
    }
    if stray.is_empty() {
        return Ok(());
    }
    let (count, stray) = (stray.len(), quoted(&stray));
    Err(Stop::runtime(format!(
        "{tag}: seam split left {count} stray non-solid/zero-volume body(ies) in the component: {stray}"
    )))
}

/// Whether a body has this name, or this name with a number that Fusion put behind it, like `lattice (1)`.
#[track_caller]
pub fn is_piece_of(body: &BRepBody, name: &str) -> Result<bool> {
    Ok(body.name()? == name || body.name()?.starts_with(&format!("{name} (")))
}

/// Moves the bodies with these names each into a component of its own below the layer, so that the browser can switch
/// them on and off one by one. The others stay in the layer. Gives back the names and the moved bodies, which are new
/// objects: the old ones are stale after the move.
#[track_caller]
pub fn into_own_components(layer: &Occurrence, names: &[&str]) -> Result<Vec<(String, BRepBody)>> {
    // First the list, then the moves: each move takes a body out of it.
    let found = with_names(&layer.component()?, names)?;
    let there = names_of(&found)?;
    let mut missing: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    missing.retain(|name| !there.contains(name));
    if !missing.is_empty() {
        missing.sort();
        let layer_name = layer.component()?.name()?;
        let mut have = names_of(&layer.component()?.b_rep_bodies()?.items()?)?;
        have.sort();
        let (missing, have) = (quoted(&missing), quoted(&have));
        return Err(Stop::runtime(format!(
            "split_bodies_into_sub_occurrences: body name(s) {missing} not found in '{layer_name}' (have {have})"
        )));
    }
    found.iter().map(|body| into_own_component(layer, body)).collect()
}

#[track_caller]
fn into_own_component(layer: &Occurrence, body: &BRepBody) -> Result<(String, BRepBody)> {
    let name = body.name()?;
    let own = layer.component()?.occurrences()?.add_new_component(&unmoved()?)?;
    own.component()?.set_name(&name)?;
    body.move_to_component(&own)?;
    match with_names(&own.component()?, &[&name])?.into_iter().next() {
        Some(moved) => Ok((name, moved)),
        None => Err(Stop::runtime(format!(
            "split_bodies_into_sub_occurrences: '{name}' not found in its new sub-occurrence after moveToComponent"
        ))),
    }
}

/// The bodies that have one of these names.
#[track_caller]
fn with_names(component: &Component, names: &[&str]) -> Result<Vec<BRepBody>> {
    let mut found = Vec::new();
    for body in component.b_rep_bodies()?.items()? {
        if names.contains(&body.name()?.as_str()) {
            found.push(body);
        }
    }
    Ok(found)
}

#[track_caller]
fn names_of(bodies: &[BRepBody]) -> Result<Vec<String>> {
    bodies.iter().map(|body| body.name()).collect()
}

/// Names as Python writes a list of them.
fn quoted(names: &[String]) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("'{name}'")).collect();
    format!("[{}]", names.join(", "))
}
