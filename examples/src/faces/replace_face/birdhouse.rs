// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A nest box whose flat top rim is replaced by a slanted plane, so that the roof board lies on it and sheds the rain.

use crate::draw::{at, block, level, raise, rod, rounded_rectangle};
use crate::faces::history::pick::{area, chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Topology, Vec3, cut,
    face::{Target, replace_face},
    join, measure, moved,
    surface::Surface,
    topology, turn,
};

pub(super) const EXAMPLE: Example = Example {
    key: "birdhouse",
    name: "Nest box with a slanted roof",
    about: "A nest box is drawn with a flat top. Rain would stand on a flat roof, so the top rim of the four walls is \
            replaced by a slanted plane. The walls grow on the high side and shrink on the low side, and the roof board \
            lies flat on them.",
    look_at: "From left to right: the box with its flat rim in red, the box after the change with the roof board held \
              above it, and the finished box. Change the slope and the side to which the roof falls.",
    variants: &["by a plane, a face or a surface body, neighbours follow"],
    settings: &[
        Setting::angle("slope", "Slope of the roof", 18.0, 6.0, 30.0),
        Setting::choice("falls", "The roof falls to the", &["front", "back", "side"]),
        Setting::length("hole", "Diameter of the entrance hole", 32.0, 26.0, 40.0),
    ],
    build,
};

/// Half the width and half the depth of the box, its walls, and the height of the middle of the rim.
const HALF: (f64, f64) = (60.0, 55.0);
const WALL: f64 = 10.0;
const HIGH: f64 = 160.0;
/// The height of the entrance hole.
const HOLE_AT: f64 = 98.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (slope, hole) = (values.angle("slope")?, values.number("hole")? / 2.0);
    let (axis, sense) = match values.choice("falls")? {
        "front" => (Vec3::X, 1.0),
        "back" => (Vec3::X, -1.0),
        _ => (Vec3::Y, 1.0),
    };
    stage.step("Flat box", "Four walls of 10 mm on a floor, an entrance hole in the front, and a perch below it.");
    let flat = body_of(stage, hole)?;

    stage.step("Replace", "The flat rim of the walls is replaced by a plane that slopes about the middle of the rim.");
    let own = topology(&stage.shapes, &flat)?;
    let top = chosen(&stage.shapes, &own, |face| face.looks(Vec3::Z) && (face.centre.z - HIGH).abs() < 1e-6)?;
    let pivot = Axis { origin: Vec3::Z * HIGH, direction: axis };
    let tilt = turn(&pivot, slope * sense)?;
    let normal = tilt.vector(Vec3::Z);
    let plane =
        Surface::Plane { frame: Frame::around(Vec3::Z * HIGH, normal).ok_or_else(|| Error::argument("no frame"))? };
    let slanted = replace_face(&mut stage.shapes, &flat, &own, &top, Target::Surface(&plane))?;
    let new = topology(&stage.shapes, &slanted)?;
    let rim = chosen(&stage.shapes, &new, |face| face.looks(normal))?;
    // The plane turns about the middle of the rim: as much is added on one side as is lost on the other.
    let before = measure(&stage.shapes, &flat)?.volume;
    stage.proof("Volume of the slanted box", measure(&stage.shapes, &slanted)?.volume, "mm³", before);
    stage.proof("Area of the slanted rim", area(&new, &rim), "mm²", area(&own, &top) / slope.cos());
    stage.note(
        "The high side stands higher than the low side by",
        2.0 * (if axis.x > 0.5 { HALF.1 } else { HALF.0 }) * slope.tan(),
        "mm",
    );

    stage.step("Roof board", "A board of 10 mm, turned by the same angle, lies on the slanted rim.");
    let (x, y) = HALF;
    let board = rounded_rectangle(at(-x - 14.0, -y - 16.0), at(x + 14.0, y + 14.0), 6.0)?;
    let board = raise(&mut stage.shapes, &level(HIGH), &[board], 10.0)?;
    let roof = moved(&mut stage.shapes, &board, &tilt)?;

    stage.step("Side by side", "The flat box, the changed box with its roof held above, and the finished box.");
    painted(stage, "Flat box", &flat, &own, &top, -230.0)?;
    painted(stage, "Changed box", &slanted, &new, &rim, 0.0)?;
    let lifted = shifted(stage, &roof, Vec3::Z * 115.0)?;
    stage.show("Roof held above", Look::Copper, lifted)?;
    stage.before("Flat box, as drawn", flat)?;
    let finished = shifted(stage, &slanted, Vec3::X * 230.0)?;
    stage.show("Finished box", Look::Wood, finished)?;
    let roof = shifted(stage, &roof, Vec3::X * 230.0)?;
    stage.show("Roof", Look::Copper, roof)?;
    Ok(())
}

fn body_of(stage: &mut Stage, hole: f64) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let (x, y) = HALF;
    let outer = block(shapes, Vec3::new(-x, -y, 0.0), Vec3::new(x, y, HIGH))?;
    let inner = block(shapes, Vec3::new(-x + WALL, -y + WALL, WALL), Vec3::new(x - WALL, y - WALL, HIGH + 10.0))?;
    let walls = cut(shapes, &outer, &[&inner])?;
    // Set into the front wall by 4 mm, so that the perch and the wall overlap.
    let perch = rod(shapes, Vec3::new(0.0, -y - 24.0, HOLE_AT - 34.0), Vec3::new(0.0, -y + 4.0, HOLE_AT - 34.0), 5.0)?;
    let whole = join(shapes, &[&walls, &perch])?;
    let door = rod(shapes, Vec3::new(0.0, -y - 5.0, HOLE_AT), Vec3::new(0.0, -y + WALL + 5.0, HOLE_AT), hole)?;
    let mut tools = vec![door];
    for side in [-1.0, 1.0] {
        // Two air slots high up in each side wall, below the lowest place of the rim.
        for depth in [-15.0, 15.0] {
            let slot = block(
                shapes,
                Vec3::new(side * x - WALL - 3.0, depth - 7.0, 100.0),
                Vec3::new(side * x + WALL + 3.0, depth + 7.0, 105.0),
            )?;
            tools.push(slot);
        }
    }
    cut(shapes, &whole, &tools.iter().collect::<Vec<_>>())
}

fn painted(stage: &mut Stage, name: &str, body: &Body, own: &Topology, face: &[u32], by: f64) -> Result<()> {
    let others: Vec<u32> = (0..own.faces.len() as u32).filter(|f| !face.contains(f)).collect();
    for (faces, look, what) in [(face, Look::Red, "rim"), (&others[..], Look::Aluminium, "other faces")] {
        let sheet = only(body, own, faces)?;
        let sheet = shifted(stage, &sheet, Vec3::X * by)?;
        stage.show(format!("{name}: {what}"), look, sheet)?;
    }
    Ok(())
}

fn shifted(stage: &mut Stage, body: &Body, way: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: way, ..Matrix::IDENTITY })
}
