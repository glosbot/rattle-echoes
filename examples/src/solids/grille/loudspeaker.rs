// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A loudspeaker box whose front cover is a plate full of round holes.

use super::facing;
use crate::draw::{at, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, cut, measure,
    plastic::{Grid, Grille, Opening, grille, openings},
    solid::{End, cone, cuboid, sphere, torus},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "loudspeaker",
    name: "Loudspeaker with its front cover",
    about: "A small loudspeaker box with a bass cone, a treble dome and a sound port. The cover keeps fingers away \
            and lets the sound through: one grille step cuts all its round holes, in straight rows, and leaves a whole \
            rim around them.",
    look_at: "The cover stands beside the box; put it on with the switch. Change the holes and the web between them \
              and count how many fit.",
    variants: &["round holes in rows"],
    settings: &[
        Setting::length("hole", "Diameter of the holes", 7.0, 5.0, 12.0),
        Setting::length("web", "Material between two holes", 2.5, 2.0, 4.0),
        Setting::length("margin", "Rim without holes", 14.0, 8.0, 30.0),
        Setting::switch("on", "Put the cover on the box", false),
    ],
    build,
};

/// Width, height and depth of the box, and the thickness of the cover.
const WIDTH: f64 = 180.0;
const HEIGHT: f64 = 280.0;
const DEPTH: f64 = 150.0;
const PLATE: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (hole, web) = (values.number("hole")?, values.number("web")?);
    let margin = values.number("margin")?;

    stage.step("Box", "A wooden box with a room for each speaker and a port that lets the bass out.");
    let shapes = &mut stage.shapes;
    let middle = Frame { origin: Vec3::new(0.0, DEPTH / 2.0, HEIGHT / 2.0), ..Frame::WORLD };
    let block = cuboid(shapes, &middle, Vec3::new(WIDTH, DEPTH, HEIGHT))?;
    let mut rooms = Vec::new();
    for (z, radius, deep) in [(112.0, 68.0, 45.0), (222.0, 30.0, 20.0), (27.0, 13.0, 60.0)] {
        rooms.push(tube(shapes, z, [radius, radius], [-1.0, deep])?);
    }
    let wood = cut(shapes, &block, &rooms.iter().collect::<Vec<_>>())?;
    stage.show("Box", Look::Wood, wood)?;
    let mut feet = Vec::new();
    for x in [-70.0, 70.0] {
        for y in [20.0, DEPTH - 20.0] {
            let low = End { centre: Vec3::new(x, y, -10.0), radius: 8.0 };
            feet.push(cone(&mut stage.shapes, low, End { centre: Vec3::new(x, y, 0.0), radius: 12.0 })?);
        }
    }
    stage.show("Feet", Look::Black, together(&feet)?)?;

    stage.step("Speakers", "A bass cone with its soft ring, and a small dome for the high tones.");
    bass(stage, 112.0)?;
    treble(stage, 222.0)?;

    stage.step("Cover plate", format!("A plate of {PLATE} mm with round corners, as large as the front of the box."));
    // The cover stands beside the box or lies on its front.
    let shift = if values.is_on("on")? { 0.0 } else { WIDTH + 30.0 };
    let place = facing(Vec3::new(shift, -PLATE, 0.0));
    let outline = rounded_rectangle(at(-WIDTH / 2.0, 0.0), at(WIDTH / 2.0, HEIGHT), 14.0)?;
    let low = Frame { origin: place.origin - place.z * PLATE, ..place };
    let plate = crate::draw::raise(&mut stage.shapes, &low, std::slice::from_ref(&outline), PLATE)?;
    stage.before("Cover without holes", plate.clone())?;
    let before = measure(&stage.shapes, &plate)?.volume;

    stage.step("Holes", format!("{hole} mm holes, {web} mm apart, {margin} mm away from the edge at least."));
    let step = hole + web;
    let grid = Grid { start: at(0.0, HEIGHT / 2.0), step: [step, step], shifted: false, turn: 0.0 };
    let field = Grille { opening: Opening::Round(hole), grid, margin, depth: None };
    let outline = [outline];
    let count = openings(&outline, &field)?.len() as f64;
    let cover = grille(&mut stage.shapes, &plate, &place, &outline, &field)?;
    let removed = before - measure(&stage.shapes, &cover)?.volume;
    stage.note("Holes", count, "");
    stage.proof("Material cut out", removed, "mm³", count * PI * hole * hole / 4.0 * PLATE);
    stage.note("Open share of the front", count * PI * hole * hole / 4.0 / (WIDTH * HEIGHT), "");
    stage.show("Cover", Look::Black, cover)?;
    Ok(())
}

/// A round piece along the axis into the box at this height, from one depth to another.
fn tube(shapes: &mut Shapes, z: f64, radii: [f64; 2], depth: [f64; 2]) -> Result<Body> {
    let end = |y: f64, radius: f64| End { centre: Vec3::new(0.0, y, z), radius };
    cone(shapes, end(depth[0], radii[0]), end(depth[1], radii[1]))
}

/// The bass speaker: a hollow cone, a ring around its mouth and a cap in the middle.
fn bass(stage: &mut Stage, z: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    let skin = tube(shapes, z, [59.0, 22.0], [6.0, 40.0])?;
    let hollow = tube(shapes, z, [59.0, 22.0], [3.0, 37.0])?;
    let paper = cut(shapes, &skin, &[&hollow])?;
    let around = Axis { origin: Vec3::new(0.0, 6.0, z), direction: -Vec3::Y };
    let ring = torus(shapes, &around, 64.0, 3.8)?;
    let dome = sphere(shapes, Vec3::new(0.0, 45.0, z), 17.0)?;
    let keep = tube(shapes, z, [19.0, 19.0], [20.0, 37.0])?;
    let cap = echoes_kernel::intersect(shapes, &dome, &keep)?;
    stage.show("Bass cone", Look::Grey, paper)?;
    stage.show("Soft ring", Look::Black, ring)?;
    stage.show("Cap", Look::Aluminium, cap)?;
    Ok(())
}

/// The treble speaker: a flat ring with a dome in it.
fn treble(stage: &mut Stage, z: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    let disc = tube(shapes, z, [29.0, 29.0], [3.0, 10.0])?;
    let opening = tube(shapes, z, [17.0, 17.0], [0.0, 12.0])?;
    let ring = cut(shapes, &disc, &[&opening])?;
    let ball = sphere(shapes, Vec3::new(0.0, 17.0, z), 14.0)?;
    let keep = tube(shapes, z, [15.0, 15.0], [0.0, 12.0])?;
    let dome = echoes_kernel::intersect(shapes, &ball, &keep)?;
    stage.show("Treble ring", Look::Aluminium, ring)?;
    stage.show("Treble dome", Look::Copper, dome)?;
    Ok(())
}
