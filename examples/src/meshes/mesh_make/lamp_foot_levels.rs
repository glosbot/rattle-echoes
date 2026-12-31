// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A turned lamp foot in four-sided pieces, and in three levels of detail for a picture.

use super::facets::{faces, measured, pieces};
use crate::draw::{arc, at, border, line};
use crate::meshes::mesh_boolean::facet::shifted;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3,
    solid::{Revolve, revolve},
    topology,
    triangles::{Fineness, Pattern, level_within, levels, triangles},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "lamp_foot_levels",
    name: "Lamp foot with levels of detail",
    about: "A turned foot for a table lamp with a bore for its cable. For a calculation or for further modelling it becomes \
            four-sided pieces; for a picture it is made in three levels of detail, and the coarsest one that still looks \
            exact from the chosen distance is taken.",
    look_at: "Front left the exact foot, front right its four-sided pieces (blue), any triangles between them red. Behind them the three levels of detail; the green one is chosen for the viewing distance.",
    variants: &["with a chosen distance, angle or longest side, coarser and finer"],
    settings: &[
        Setting::length("side", "Longest side of the four-sided pieces", 7.0, 5.0, 12.0),
        Setting::factor("finest", "Distance of the finest level in mm", 0.1, 0.05, 0.2),
        Setting::factor("step", "How much coarser each level is than the one before", 5.0, 3.0, 6.0),
        Setting::factor("viewer", "Viewing distance in metres", 5.0, 0.5, 20.0),
    ],
    build,
};

/// The foot: a disc, a hollowed neck, a ball, a collar and the socket, turned about the axis with a bore for the cable.
fn foot(shapes: &mut Shapes) -> Result<Body> {
    // In the plane of the outline, x is the radius and y the height.
    let outline = border([
        line(at(4.0, 0.0), at(44.0, 0.0))?,
        line(at(44.0, 0.0), at(44.0, 7.0))?,
        line(at(44.0, 7.0), at(40.0, 11.0))?,
        line(at(40.0, 11.0), at(34.0, 11.0))?,
        arc(at(34.0, 33.0), 22.0, 3.0 * FRAC_PI_2, PI),
        line(at(12.0, 33.0), at(12.0, 36.0))?,
        arc(at(12.0, 50.0), 14.0, -FRAC_PI_2, FRAC_PI_2),
        line(at(12.0, 64.0), at(12.0, 70.0))?,
        line(at(12.0, 70.0), at(17.0, 70.0))?,
        line(at(17.0, 70.0), at(17.0, 82.0))?,
        line(at(17.0, 82.0), at(4.0, 82.0))?,
        line(at(4.0, 82.0), at(4.0, 0.0))?,
    ]);
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place: upright, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (side, finest) = (values.number("side")?, values.number("finest")?);
    let (step, viewer) = (values.number("step")?, values.number("viewer")?);

    stage.step("Lamp foot", "An outline with a bore for the cable, turned about the axis.");
    let body = foot(&mut stage.shapes)?;
    let exact = shifted(&mut stage.shapes, &body, Vec3::new(-55.0, -110.0, 0.0))?;
    stage.show("Exact lamp foot", Look::Brass, exact)?;
    let faces_of = topology(&stage.shapes, &body)?;

    stage.step("Four-sided pieces", "Rows and columns wherever a face allows them, triangles only between them. A piece that is not flat is drawn as its two halves.");
    let fineness =
        Fineness { distance: 0.2, longest: side, pattern: Pattern::Quads { growth: 1.3 }, ..Fineness::default() };
    let quads = triangles(&stage.shapes, &body, &faces_of, &fineness)
        .map_err(|e| echoes_kernel::Error { text: format!("quads: {}", e.text), ..e })?;
    measured(stage, "Four-sided", &body, &quads, 1)?;
    let (four, three): (Vec<_>, Vec<_>) = pieces(&quads).into_iter().partition(|piece| piece.len() == 4);
    let beside = Vec3::new(55.0, -110.0, 0.0);
    faces(stage, "Four-sided pieces", Look::Blue, &quads, &four, beside)?;
    faces(stage, "Triangles between them", Look::Red, &quads, &three, beside)?;

    stage.step(
        "Levels of detail",
        "The same foot three times, each level coarser. A dot on the screen covers about 0.3 mm per metre of viewing \
         distance; the coarsest level within half a dot is taken.",
    );
    // Steps of up to 57 degrees on a circle, so that the distance decides.
    let wanted = [0.0, 1.0, 2.0].map(|level: f64| Fineness {
        distance: finest * step.powf(level),
        angle: 1.0,
        ..Fineness::default()
    });
    let made = levels(&stage.shapes, &body, &faces_of, &wanted)
        .map_err(|e| echoes_kernel::Error { text: format!("levels: {}", e.text), ..e })?;
    let allowed = viewer * 0.15;
    let chosen = level_within(&made, allowed).unwrap_or(0);
    stage.note("Allowed distance for this viewer", allowed, "mm");
    stage.note("Chosen level (1 is the finest)", chosen as f64 + 1.0, "");
    for (number, level) in made.iter().enumerate() {
        let label = format!("Level {}", number + 1);
        measured(stage, &label, &body, level, 1)?;
        let look = if number == chosen { Look::Green } else { Look::Aluminium };
        let place = Vec3::new(-110.0 + 110.0 * number as f64, 130.0, 0.0);
        faces(stage, &label, look, level, &pieces(level), place)?;
    }
    Ok(())
}
