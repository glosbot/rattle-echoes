// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! STEP.

mod bearing_flange;
mod caster;
mod coped_branch;
mod pcurve;
mod signs;
mod twisted_bottle;
mod valve_body;

use crate::draw::{at, polygon};
use crate::{Example, Look};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    file::{self, exact::Color},
    measure,
    solid::{Revolve, revolve},
};
use std::f64::consts::TAU;

pub(super) const ABOUT: &str = "Writes bodies with their exact faces, names, colours and parts into a STEP file, the \
                                common language of CAD programs, and reads such files back.";

pub(super) const EXAMPLES: &[Example] =
    &[caster::EXAMPLE, valve_body::EXAMPLE, twisted_bottle::EXAMPLE, bearing_flange::EXAMPLE, coped_branch::EXAMPLE];

/// The colours that these designs write, by the names that the file keeps.
const PAINT: [(Look, &str, [f64; 3]); 8] = [
    (Look::Steel, "Steel", [0.45, 0.48, 0.53]),
    (Look::Aluminium, "Aluminium", [0.68, 0.70, 0.73]),
    (Look::Brass, "Brass", [0.78, 0.65, 0.30]),
    (Look::Black, "Black rubber", [0.15, 0.15, 0.16]),
    (Look::Red, "Red", [0.70, 0.22, 0.20]),
    (Look::Blue, "Blue", [0.25, 0.45, 0.70]),
    (Look::Green, "Green", [0.30, 0.55, 0.38]),
    (Look::Clear, "Clear glass", [0.70, 0.85, 0.95]),
];

/// A part for the file: its name, its look and its body.
struct Named {
    name: &'static str,
    look: Look,
    body: Body,
}

/// A part at a place: the name of this one, the number of the part, and where it goes.
type Placing = (String, usize, Matrix);

/// A body that came back from the file.
struct Back {
    name: String,
    part: String,
    look: Look,
    body: Body,
}

/// The STEP file of the parts at their places.
fn file_of(shapes: &Shapes, parts: &[Named], places: &[Placing]) -> Result<Vec<u8>> {
    let looks = PAINT.iter().map(|&(look, name, rgb)| file::Look {
        color: Color { name: name.into(), rgb, opacity: if look == Look::Clear { 0.5 } else { 1.0 } },
        metalness: 0.0,
        roughness: 0.5,
    });
    let number = |look: Look| PAINT.iter().position(|paint| paint.0 == look);
    let scene = file::Scene {
        name: "assembly",
        program: "rattle",
        shapes,
        looks: looks.collect(),
        parts: parts
            .iter()
            .map(|p| file::Part { name: p.name, body: &p.body, look: number(p.look), faces: Vec::new() })
            .collect(),
        items: places.iter().map(|(name, part, place)| file::Item { name, part: *part, place: Some(*place) }).collect(),
    };
    let made = file::step::model(&scene)?;
    if let Some(note) = made.notes.first() {
        return Err(Error::refused(format!("the file would not be exact: {note}")));
    }
    let header = file::step::Header { name: "assembly.step".into(), system: "rattle".into(), ..Default::default() };
    Ok(file::step::write(&made.model, &header)?)
}

/// Reads a STEP file and makes a body of each solid in it, at its place and with the colour that the file says.
fn read_back(shapes: &mut Shapes, data: &[u8]) -> Result<Vec<Back>> {
    let step = file::step::read(data)?;
    let placed = step.model.placed(1000).ok_or_else(|| Error::refused("the file has too many parts"))?;
    // The names of the places stand in the product that holds them all, in the order of the places.
    let names: Vec<&str> = step
        .model
        .roots
        .iter()
        .flat_map(|&root| step.model.products[root].parts.iter().map(|part| part.name.as_str()))
        .collect();
    let mut all = Vec::new();
    for (number, one) in placed.into_iter().enumerate() {
        let body = file::faces::body(shapes, one.body)?;
        let body = echoes_kernel::moved(shapes, &body, &one.place)?;
        let colour = one.body.color.as_ref().map(|color| color.name.as_str());
        let look = PAINT.iter().find(|paint| Some(paint.1) == colour).map(|paint| paint.0);
        let look = look.ok_or_else(|| Error::argument("a colour that was not written"))?;
        let name = names.get(number).copied().unwrap_or(&one.body.name).to_string();
        all.push(Back { name, part: one.body.name.clone(), look, body });
    }
    Ok(all)
}

/// The volume of bodies together.
fn volume<'a>(shapes: &Shapes, bodies: impl IntoIterator<Item = &'a Body>) -> Result<f64> {
    bodies.into_iter().map(|body| Ok(measure(shapes, body)?.volume)).sum()
}

/// How often a word stands in the file.
fn count(data: &[u8], word: &str) -> f64 {
    data.windows(word.len()).filter(|window| *window == word.as_bytes()).count() as f64
}

/// A wheel around the y axis through `centre` from its half outline: pairs of radius and distance from the middle.
fn turned(shapes: &mut Shapes, centre: Vec3, outline: &[(f64, f64)]) -> Result<Body> {
    let place = Frame { origin: centre, x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
    let corners: Vec<Vec3> = outline.iter().map(|&(radius, side)| at(radius, side)).collect();
    let axis = Axis { origin: centre, direction: Vec3::Y };
    let step = Revolve { place, borders: &[polygon(&corners)?], axis, start: 0.0, end: TAU, solid: true };
    revolve(shapes, &step)
}
