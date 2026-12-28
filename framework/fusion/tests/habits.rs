// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! How Fusion behaves, one test per habit, with the shapes of the real kernel.

#[path = "habits/across.rs"]
mod across;
#[path = "habits/again.rs"]
mod again;
#[path = "habits/answers.rs"]
mod answers;
#[path = "habits/boxes.rs"]
mod boxes;
#[path = "habits/browser.rs"]
mod browser;
#[path = "habits/combines.rs"]
mod combines;
#[path = "habits/copies.rs"]
mod copies;
#[path = "habits/direct.rs"]
mod direct;
#[path = "habits/documents.rs"]
mod documents;
#[path = "habits/drawn.rs"]
mod drawn;
#[path = "habits/edges.rs"]
mod edges;
#[path = "habits/elsewhere.rs"]
mod elsewhere;
#[path = "habits/ends.rs"]
mod ends;
#[path = "habits/exports.rs"]
mod exports;
#[path = "habits/first_edge.rs"]
mod first_edge;
#[path = "habits/grooves.rs"]
mod grooves;
#[path = "habits/hand.rs"]
mod hand;
#[path = "habits/imports.rs"]
mod imports;
#[path = "habits/joins.rs"]
mod joins;
#[path = "habits/lofts.rs"]
mod lofts;
#[path = "habits/moves.rs"]
mod moves;
#[path = "habits/numbers.rs"]
mod numbers;
#[path = "habits/open.rs"]
mod open;
#[path = "habits/overlaps.rs"]
mod overlaps;
#[path = "habits/patterns.rs"]
mod patterns;
#[path = "habits/pictures.rs"]
mod pictures;
#[path = "habits/places.rs"]
mod places;
#[path = "habits/round_faces.rs"]
mod round_faces;
#[path = "habits/seen.rs"]
mod seen;
#[path = "habits/spline_faces.rs"]
mod spline_faces;
#[path = "habits/splits.rs"]
mod splits;
#[path = "habits/temporary.rs"]
mod temporary;
#[path = "habits/tokens.rs"]
mod tokens;
#[path = "habits/turned.rs"]
mod turned;

use fusion::FeatureOperations::*;
use fusion::*;
use std::rc::Rc;

fn empty() -> Result<(App, Component)> {
    let app = App::new(Rc::new(design::Rattle));
    let root = app.root()?;
    Ok((app, root))
}

/// A sketch on XY with rectangles, each given as left, front, right, back in centimetres.
fn sketch(root: &Component, rectangles: &[[f64; 4]]) -> Result<Sketch> {
    let sketch = root.sketches()?.add(&root.x_y_construction_plane()?, None)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    for [left, front, right, back] in rectangles {
        lines.add_two_point_rectangle(&Point3D::create(*left, *front, 0.0)?, &Point3D::create(*right, *back, 0.0)?)?;
    }
    Ok(sketch)
}

fn extrude(
    root: &Component,
    profile: &impl Object,
    height: f64,
    operation: FeatureOperations,
    bodies: Option<&[BRepBody]>,
) -> Result<ExtrudeFeature> {
    let extrudes = root.features()?.extrude_features()?;
    let input = extrudes.create_input(profile, operation)?;
    input.set_distance_extent(false, &ValueInput::create_by_real(height)?)?;
    if let Some(bodies) = bodies {
        input.set_participant_bodies(bodies)?;
    }
    extrudes.add(&input)
}

/// One rectangle, from the sketch up to the height.
fn block(
    root: &Component,
    rectangle: [f64; 4],
    height: f64,
    operation: FeatureOperations,
    bodies: Option<&[BRepBody]>,
) -> Result<ExtrudeFeature> {
    extrude(root, &sketch(root, &[rectangle])?.profiles()?.item(0)?, height, operation, bodies)
}

/// A new body.
fn body(root: &Component, rectangle: [f64; 4], height: f64) -> Result<BRepBody> {
    block(root, rectangle, height, NewBodyFeatureOperation, None)?.bodies()?.item(0)
}

fn all_of(items: &[impl Object]) -> Result<ObjectCollection> {
    let list = ObjectCollection::create()?;
    for item in items {
        list.add(item)?;
    }
    Ok(list)
}

/// The bodies with their volumes in cubic centimetres, rounded to a millionth.
fn bodies(list: &BRepBodies) -> Result<Vec<(String, f64)>> {
    list.all()?.iter().map(|body| Ok((body.name()?, (body.volume()? * 1e6).round() / 1e6))).collect()
}

fn named(list: &[(&str, f64)]) -> Vec<(String, f64)> {
    list.iter().map(|(name, volume)| (name.to_string(), *volume)).collect()
}

fn xyz(point: &Point3D) -> Result<[f64; 3]> {
    Ok([point.x()?, point.y()?, point.z()?])
}

fn is_healthy(feature: &Feature) -> Result<bool> {
    let healthy = feature.health_state()? == FeatureHealthStates::HealthyFeatureHealthState;
    assert_eq!(healthy, feature.error_or_warning_message()?.is_empty());
    Ok(healthy)
}
