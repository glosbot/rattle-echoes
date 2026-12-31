// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Recognise holes, roundings and pockets of a foreign body.

mod camera_plate;
mod pump_housing;
mod wheel_hub;

use crate::draw::wires;
use crate::{Example, Look, Stage};
use echoes_kernel::{
    Body, Error, Matrix, Mesh, Result, Vec3,
    curve::{Curve, Segment},
    file,
    inspect::{Features, Subject},
    moved, topology,
};
use std::collections::BTreeMap;

pub(super) const ABOUT: &str = "Looks at a body from a file, which has no history, only faces and edges, and names what a \
                                person would see in it: holes with their steps, pins that stand on it, roundings, \
                                bevels, pockets and ribs, each with its sizes.";

pub(super) const EXAMPLES: &[Example] = &[pump_housing::EXAMPLE, camera_plate::EXAMPLE, wheel_hub::EXAMPLE];

/// The only variant.
const VARIANTS: &[&str] = &["lists of holes, roundings, bevels, pockets with their sizes"];

/// Writes the body as a STEP file and reads it back: faces and edges are left, and no step that made it.
fn foreign(stage: &mut Stage, body: &Body) -> Result<Body> {
    let scene = file::Scene {
        name: "part",
        program: "rattle",
        shapes: &stage.shapes,
        looks: Vec::new(),
        parts: vec![file::Part { name: "part", body, look: None, faces: Vec::new() }],
        items: vec![file::Item { name: "part", part: 0, place: None }],
    };
    let made = file::step::model(&scene)?;
    let header = file::step::Header { name: "part.step".into(), system: "rattle".into(), ..Default::default() };
    let data = file::step::write(&made.model, &header)?;
    let step = file::step::read(&data)?;
    let exact = step.model.products.iter().flat_map(|product| &product.bodies).next();
    let exact = exact.ok_or_else(|| Error::broken("the file has no body"))?;
    file::faces::body(&mut stage.shapes, exact)
}

/// Shows the part as it came from the file and, `aside` of it, the same skin with a colour for each kind of feature and
/// the axes of the holes as wires. Says how many there are of each, and returns the lists.
fn found(stage: &mut Stage, body: &Body, aside: Vec3, widest: f64) -> Result<Features> {
    let faces = topology(&stage.shapes, body)?;
    let subject = Subject::new(&stage.shapes, body, &faces)?;
    let found = subject.features(Vec3::Z, widest)?;
    // Where a face belongs to several kinds, the first one here gives its colour.
    let kinds: [(&str, Look, Vec<u32>); 7] = [
        ("Bevels", Look::Copper, found.bevels.iter().flat_map(|x| x.faces.clone()).collect()),
        ("Holes", Look::Blue, found.holes.iter().flat_map(|x| x.faces.clone()).collect()),
        ("Ribs", Look::Red, found.ribs.iter().flat_map(|x| x.faces.clone()).collect()),
        ("Pockets", Look::Green, found.pockets.iter().flat_map(|x| x.floors.iter().chain(&x.walls).copied()).collect()),
        ("Roundings", Look::Yellow, found.roundings.iter().flat_map(|x| x.faces.clone()).collect()),
        ("Pins standing on a face", Look::Steel, found.bosses.iter().flat_map(|x| x.faces.clone()).collect()),
        ("Plain faces", Look::White, found.plain.clone()),
    ];
    let mut taken = vec![false; faces.faces.len()];
    let shift = Matrix { origin: aside, ..Matrix::IDENTITY };
    let mut pieces = Vec::new();
    for (name, look, members) in kinds {
        let mut mesh = Mesh::default();
        // The points of the body that are taken over, each once, so that no edge is drawn inside a face.
        let mut numbers = BTreeMap::new();
        for face in members {
            if std::mem::replace(&mut taken[face as usize], true) {
                continue;
            }
            for &triangle in &faces.faces[face as usize].triangles {
                let corners = body.mesh.triangles[triangle as usize].map(|i| {
                    *numbers.entry(i).or_insert_with(|| {
                        mesh.points.push(body.mesh.points[i as usize]);
                        mesh.points.len() as u32 - 1
                    })
                });
                mesh.triangles.push(corners);
                mesh.surfaces.push(body.mesh.surfaces[triangle as usize]);
            }
        }
        if !mesh.triangles.is_empty() {
            pieces.push((name, look, Body { mesh, solid: false }));
        }
    }
    stage.show("Part from the file", Look::Aluminium, body.clone())?;
    for (name, look, piece) in pieces {
        let piece = moved(&mut stage.shapes, &piece, &shift)?;
        stage.show(format!("Recognised: {name}"), look, piece)?;
    }
    let axes: Vec<Segment> = found
        .holes
        .iter()
        .map(|hole| {
            let (start, way) = (hole.axis.origin + aside - hole.axis.direction * 7.0, hole.axis.direction);
            let length = hole.depth + if hole.through { 14.0 } else { 7.0 };
            Segment { curve: Curve::Line { origin: start, direction: way }, start: 0.0, end: length }
        })
        .collect();
    if !axes.is_empty() {
        let wire = wires(&mut stage.shapes, &axes, 0.8)?;
        stage.mark("Axes of the holes", wire)?;
    }
    for (name, count) in [
        ("Holes", found.holes.len()),
        ("Pins standing on a face", found.bosses.len()),
        ("Rounding chains", found.roundings.len()),
        ("Bevels", found.bevels.len()),
        ("Pockets", found.pockets.len()),
        ("Ribs", found.ribs.len()),
        ("Faces without a feature", found.plain.len()),
    ] {
        stage.note(format!("{name}, how many"), count as f64, "");
    }
    Ok(found)
}
