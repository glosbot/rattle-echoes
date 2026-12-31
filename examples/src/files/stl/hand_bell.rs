// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Three hand bells: the exact one, and two that went through STL files with triangles of a chosen size.

use super::scene;
use crate::draw::{arc, at, border, line};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3,
    file::{Fineness, Unit, stl},
    join, measure, meshes, moved,
    solid::{End, Revolve, cone, revolve, sphere},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "hand_bell",
    name: "Hand bells, coarse and even",
    about: "One brass bell, three times. On the left the exact body. In the middle what comes back out of an STL file that \
            was written as text with a chosen distance and angle, on the right out of one that also limits how long the side \
            of a triangle may be.",
    look_at: "Raise the distance and the angle and watch the middle bell get corners; the size of its file falls with them. \
              The sides of the right bell are never longer than the limit, so its triangles have about one size.",
    variants: &["write as text, with chosen fineness", "read, binary and text"],
    settings: &[
        Setting::length("distance", "Farthest from the surface", 0.4, 0.02, 2.0),
        Setting::angle("angle", "Largest angle between neighbours", 24.0, 8.0, 45.0),
        Setting::length("longest", "Longest side in the right bell", 9.0, 5.0, 25.0),
        Setting::choice("form", "Written as", &["text", "binary"]),
        Setting::switch("handles", "Handles", true),
    ],
    build,
};

/// The end of the hollow curve of the skirt, in radians, and the radii inside and outside of the metal there.
const BEND: f64 = 1.3 * PI;
const SKIRT: (f64, f64) = (43.0, 40.0);

/// The bell: a dome over a skirt that bends outwards, 3 mm of brass.
fn bell(shapes: &mut Shapes) -> Result<Body> {
    let (dome, hollow) = (at(0.0, 45.0), at(62.0, 45.0));
    let on = |radius: f64| hollow + at(BEND.cos(), BEND.sin()) * radius;
    let (low, lip) = (at(43.0, 7.0), at(39.5, 6.0));
    let outline = border([
        line(at(0.0, 64.0), at(0.0, 67.0))?,
        // Outside, down to the lip
        arc(dome, 22.0, FRAC_PI_2, 0.0),
        arc(hollow, SKIRT.1, PI, BEND),
        line(on(SKIRT.1), low)?,
        line(low, lip)?,
        line(lip, on(SKIRT.0))?,
        arc(hollow, SKIRT.0, BEND, PI),
        arc(dome, 19.0, 0.0, FRAC_PI_2),
    ]);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let backwards = outline.iter().rev().map(|(_, piece)| {
        let mut piece = piece.clone();
        std::mem::swap(&mut piece.start, &mut piece.end);
        piece
    });
    let borders = [border(backwards)];
    revolve(shapes, &Revolve { place, borders: &borders, axis, start: 0.0, end: TAU, solid: true })
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let chosen = Fineness { distance: values.number("distance")?, angle: values.angle("angle")?, longest: None };
    let text = values.choice("form")? == "text";

    stage.step("The bell", "A dome of 22 mm over a skirt that bends outwards, turned out of 3 mm brass.");
    let bell = bell(&mut stage.shapes)?;
    let exact = measure(&stage.shapes, &bell)?;
    stage.note("Volume of the exact bell", exact.volume, "mm³");
    let first = moved(&mut stage.shapes, &bell, &aside(-1.0))?;
    stage.show("Exact bell", Look::Brass, first)?;

    let even = Fineness { longest: Some(values.number("longest")?), ..chosen };
    let how = [("Chosen fineness", chosen, 0.0), ("Even triangles", even, 1.0)];
    for (name, fineness, place) in how {
        stage.step(
            name,
            format!(
                "Written with at most {} mm and {:.0} degrees{}, read again, and one flat face for each triangle.",
                fineness.distance,
                fineness.angle.to_degrees(),
                fineness.longest.map_or(String::new(), |long| format!(" and no side above {long} mm"))
            ),
        );
        let options = stl::Options { text, unit: Unit::Millimeter, fineness: Some(fineness) };
        let data = stl::write_with(&scene(&stage.shapes, &bell), &options)?;
        let part = stl::read(&data)?.joined()?;
        stage.note(format!("{name}: size of the file"), data.len() as f64 / 1000.0, "kB");
        stage.note(format!("{name}: triangles"), part.triangles.len() as f64, "");
        let body = meshes::to_body::flat(&mut stage.shapes, &part.mesh(), 1e-5)?;
        stage.proof(format!("{name}: volume of the body"), measure(&stage.shapes, &body)?.volume, "mm³", part.volume());
        if let Some(limit) = fineness.longest {
            let sides = part.corners().flat_map(|[a, b, c]| [a - b, b - c, c - a]);
            let long = sides.map(|side| side.length()).fold(0.0, f64::max);
            stage.note(format!("{name}: longest side, limit {limit} mm"), long, "mm");
        }
        let body = moved(&mut stage.shapes, &body, &aside(place))?;
        stage.show(name, Look::Copper, body)?;
    }

    if values.is_on("handles")? {
        stage.step("Handles", "Turned out of beech, the same for all three.");
        for (name, place) in [("Left handle", -1.0), ("Middle handle", 0.0), ("Right handle", 1.0)] {
            let handle = handle(&mut stage.shapes)?;
            let handle = moved(&mut stage.shapes, &handle, &aside(place))?;
            stage.show(name, Look::Wood, handle)?;
        }
    }
    Ok(())
}

/// The place of a bell in the row.
fn aside(number: f64) -> Matrix {
    Matrix { origin: Vec3::X * (100.0 * number), ..Matrix::IDENTITY }
}

/// It stands on the dome, 67 mm high.
fn handle(shapes: &mut Shapes) -> Result<Body> {
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let foot = cone(shapes, end(67.0, 9.0), end(72.0, 6.0))?;
    let grip = cone(shapes, end(71.0, 5.0), end(118.0, 8.5))?;
    let knob = sphere(shapes, Vec3::Z * 121.0, 11.0)?;
    join(shapes, &[&foot, &grip, &knob])
}
