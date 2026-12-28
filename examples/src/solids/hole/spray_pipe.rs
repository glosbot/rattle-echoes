// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Holes that are square to a round pipe, and one that is not: a sprayer pipe with a slanted inlet.

use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Matrix, Result, Shapes, Vec3, cut,
    hole::{Depth, Hole, Mouth, hole, on_face},
    join, moved,
    surface::Surface,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "spray_pipe",
    name: "Spray pipe with a slanted inlet",
    about: "A pipe that sprays water from a spiral of nozzle holes. Each hole starts on the round outside and is square \
            to it there, and Next lets it stop after the first wall, so the other side of the pipe stays whole. The \
            inlet on the block is one more hole, drilled at an angle until it meets the inside of the pipe.",
    look_at: "Turn the cut pipe: every nozzle goes through one wall only. Change the slant of the inlet and the edge \
              where two round walls meet changes its shape.",
    variants: &["straight, to a depth, through all, up to a face", "with a countersink"],
    settings: &[
        Setting::count("nozzles", "Nozzles", 12, 4, 20),
        Setting::length("nozzle", "Diameter of a nozzle", 3.0, 1.0, 5.0),
        Setting::angle("spiral", "Turn from nozzle to nozzle", 30.0, 0.0, 60.0),
        Setting::angle("slant", "Slant of the inlet", 35.0, 0.0, 40.0),
    ],
    build,
};

/// The length of the pipe, and its outer and inner radius.
const LENGTH: f64 = 180.0;
const OUTER: f64 = 15.0;
const INNER: f64 = 11.0;
/// Where the inlet meets the axis of the pipe, from the middle of the pipe, and how high its block is.
const INLET: f64 = -70.0;
const TOP: f64 = 34.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Pipe", "A round pipe, 180 mm long, with a wall of 4 mm and a block for the inlet on one end.");
    let half = Vec3::X * (LENGTH / 2.0);
    let outside = rod(&mut stage.shapes, -half, half, OUTER)?;
    let (low, high) = (Vec3::new(INLET - 16.0, -13.0, 0.0), Vec3::new(INLET + 40.0, 13.0, TOP));
    let foot = block(&mut stage.shapes, low, high)?;
    let whole = join(&stage.shapes, &[&outside, &foot])?;
    // One end stays closed by 5 mm.
    let inside = rod(&mut stage.shapes, -half + Vec3::X * 5.0, half + Vec3::X, INNER)?;
    let pipe = cut(&stage.shapes, &whole, &[&inside])?;
    stage.before("Pipe without holes", pipe.clone())?;

    let nozzle = values.number("nozzle")?;
    stage.step(
        "Nozzles",
        format!("Holes of {nozzle} mm in a spiral, each through the first wall only, with a sunk mouth."),
    );
    let faces = topology(&stage.shapes, &pipe)?;
    let is_outside = |face: &echoes_kernel::Face| match &stage.shapes.surfaces[face.surface as usize] {
        Surface::Cylinder { radius, .. } => (radius - OUTER).abs() < 1e-6,
        _ => false,
    };
    let round = faces.faces.iter().position(is_outside).ok_or_else(|| Error::broken("the pipe has no outside"))?;
    let (count, spiral) = (values.count("nozzles")?, values.angle("spiral")?);
    let gap = 104.0 / f64::from(count);
    // The spiral is even to both sides of the front, and begins behind the block.
    let place = |number: u32| {
        let step = f64::from(number) - f64::from(count - 1) / 2.0;
        let angle = step * spiral;
        let out = Vec3::new(0.0, -angle.cos(), angle.sin());
        on_face(&stage.shapes, &faces, round as u32, Vec3::X * (33.0 + step * gap) + out * OUTER)
    };
    let places = (0..count).map(place).collect::<Result<Vec<_>>>()?;
    let mouth = Mouth::Sink { diameter: nozzle + 1.5, angle: 90f64.to_radians(), recess: 0.0 };
    let kind = Hole { mouth, ..Hole::new(nozzle, Depth::Next) };
    let pipe = hole(&mut stage.shapes, &pipe, &faces, &places, &kind)?;

    stage.step("Inlet", "One hole of 12 mm from the top of the block, slanted, until it is inside the pipe.");
    let slant = values.angle("slant")?;
    let way = Vec3::new(-slant.sin(), 0.0, -slant.cos());
    // It ends on the axis of the pipe, so it enters the block farther away the more it is slanted.
    let length = TOP / slant.cos();
    let enters = Vec3::X * INLET - way * length;
    let inlet = Hole::new(12.0, Depth::Shoulder(length));
    let pipe = drilled(&mut stage.shapes, &pipe, &[Axis { origin: enters, direction: way }], &inlet)?;
    stage.show("Spray pipe", Look::Brass, pipe.clone())?;

    stage.step("Cut open", "The same pipe without its front half, moved to the front.");
    let front = block(&mut stage.shapes, Vec3::new(-100.0, -50.0, -50.0), Vec3::new(100.0, 0.0, 50.0))?;
    let seen = cut(&stage.shapes, &pipe, &[&front])?;
    let aside = Matrix { origin: Vec3::Y * -50.0, ..Matrix::IDENTITY };
    let seen = moved(&mut stage.shapes, &seen, &aside)?;
    stage.show("Spray pipe, cut open", Look::Blue, seen)
}

fn drilled(shapes: &mut Shapes, body: &Body, places: &[Axis], kind: &Hole) -> Result<Body> {
    let faces = topology(shapes, body)?;
    hole(shapes, body, &faces, places, kind)
}
