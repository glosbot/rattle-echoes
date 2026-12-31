// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the designs that send bodies to another program share: the parts at their places as an exact model, the bodies
//! that come back from such a model, and the comparison of both.

use crate::draw::polygon;
use crate::{Look, Stage};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3, examine,
    file::{self, exact::Color, exact::Model},
    measure,
    sketch::Border,
    solid::{Revolve, revolve},
};
use std::f64::consts::TAU;

/// The colours that these designs send, by their names.
const PAINT: [(Look, &str, [f64; 3]); 6] = [
    (Look::Steel, "Steel", [0.45, 0.48, 0.53]),
    (Look::Aluminium, "Aluminium", [0.68, 0.70, 0.73]),
    (Look::Brass, "Brass", [0.78, 0.65, 0.30]),
    (Look::Black, "Black", [0.15, 0.15, 0.16]),
    (Look::Red, "Red", [0.70, 0.22, 0.20]),
    (Look::Blue, "Blue", [0.25, 0.45, 0.70]),
];

/// A part: its name, its look and its body.
pub(super) struct Named {
    pub(super) name: &'static str,
    pub(super) look: Look,
    pub(super) body: Body,
}

/// A part at a place: the name of this one, the number of the part, and where it goes.
pub(super) type Placing = (String, usize, Matrix);

/// A body that came back from a file, at its place.
pub(super) struct Back {
    /// The name of its place; empty where the file has no names.
    pub(super) name: String,
    /// The look that belongs to the colour of the file, where it has one.
    pub(super) look: Option<Look>,
    pub(super) body: Body,
}

/// The parts at their places as the exact model that the writers take.
pub(super) fn model(shapes: &Shapes, parts: &[Named], places: &[Placing]) -> Result<Model> {
    let looks = PAINT.iter().map(|&(_, name, rgb)| file::Look {
        color: Color { name: name.into(), rgb, opacity: 1.0 },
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
    Ok(made.model)
}

/// A kernel body of every solid of a model that was read, at its place.
pub(super) fn came_back(shapes: &mut Shapes, model: &Model) -> Result<Vec<Back>> {
    let placed = model.placed(1000).ok_or_else(|| Error::refused("the file has too many parts"))?;
    let mut all = Vec::new();
    for one in placed {
        let body = file::faces::body(shapes, one.body)?;
        let body = echoes_kernel::moved(shapes, &body, &one.place)?;
        let colour = one.body.color.as_ref().map(|color| color.name.as_str());
        let look = PAINT.iter().find(|paint| Some(paint.1) == colour).map(|paint| paint.0);
        let name = if one.path.len() > 2 { one.path[one.path.len() - 2].to_string() } else { String::new() };
        all.push(Back { name, look, body });
    }
    Ok(all)
}

/// The volume of bodies together.
pub(super) fn volume<'a>(shapes: &Shapes, bodies: impl IntoIterator<Item = &'a Body>) -> Result<f64> {
    bodies.into_iter().map(|body| Ok(measure(shapes, body)?.volume)).sum()
}

/// Compares what came back with what was sent: solids, faces and volume.
pub(super) fn compare(stage: &mut Stage, sent: &[Body], back: &[Back]) -> Result<()> {
    let sizes = |shapes: &Shapes, bodies: &[&Body]| -> Result<(usize, f64)> {
        bodies.iter().try_fold((0, 0.0), |(faces, volume), body| {
            let (topology, measure) = examine(shapes, body)?;
            Ok((faces + topology.faces.len(), volume + measure?.volume))
        })
    };
    let read: Vec<&Body> = back.iter().map(|one| &one.body).collect();
    stage.proof("Solids that came back", read.iter().filter(|body| body.solid).count() as f64, "", sent.len() as f64);
    let (faces, volume) = sizes(&stage.shapes, &sent.iter().collect::<Vec<_>>())?;
    let (came, after) = sizes(&stage.shapes, &read)?;
    stage.proof("Faces that came back", came as f64, "", faces as f64);
    stage.proof("Volume of the bodies from the file", after, "mm³", volume);
    Ok(())
}

/// A turned part around an axis through the origin: its half outline in the plane of x and y, or of z and x.
pub(super) fn turned(shapes: &mut Shapes, place: Frame, borders: &[Border]) -> Result<Body> {
    let axis = Axis { origin: place.origin, direction: place.x };
    revolve(shapes, &Revolve { place, borders, axis, start: 0.0, end: TAU, solid: true })
}

/// A polygon from pairs of a place along the axis and a radius.
pub(super) fn half(corners: &[(f64, f64)]) -> Result<Border> {
    polygon(&corners.iter().map(|&(along, radius)| Vec3::new(along, radius, 0.0)).collect::<Vec<_>>())
}

/// The outline of a bore with the groove for a key towards +y.
pub(super) fn keyed_bore(radius: f64, key: f64, deep: f64) -> Result<Border> {
    use crate::draw::{arc, at, border, line};
    let open = (key / 2.0 / radius).asin();
    let round = arc(Vec3::ZERO, radius, TAU / 4.0 + open, TAU * 1.25 - open);
    let top = radius + deep;
    Ok(border([
        round.clone(),
        line(round.end_point(), at(key / 2.0, top))?,
        line(at(key / 2.0, top), at(-key / 2.0, top))?,
        line(at(-key / 2.0, top), round.start_point())?,
    ]))
}

/// A matrix that turns the x axis to `along` and the y axis to `across`, and moves to `origin`.
pub(super) fn towards(origin: Vec3, along: Vec3, across: Vec3) -> Matrix {
    Matrix { x: along, y: across, z: along.cross(across), origin }
}

/// The number of entries of each asked type in an IGES file: every entry has two lines with a D in column 73.
pub(super) fn entries(data: &[u8], kind: u32) -> f64 {
    let lines = data.split(|&byte| byte == b'\n').filter(|line| line.get(72) == Some(&b'D'));
    let types = lines.step_by(2).filter_map(|line| std::str::from_utf8(&line[..8]).ok()?.trim().parse::<u32>().ok());
    types.filter(|&found| found == kind).count() as f64
}
