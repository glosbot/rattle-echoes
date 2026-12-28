// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A stepped gable of bricks: many small fronts before, one face after joining and cutting.

use crate::draw::{arc, at, block, border, line};
use crate::faces::history::pick::{area, chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, moved,
    solid::{Extrude, extrude},
    topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "gable",
    name: "Stepped gable of bricks",
    about: "The end wall of a model house is built brick by brick and then joined. All the small fronts lie in one \
            plane and touch, so they become one face, even after a door and a round window are cut through the wall.",
    look_at: "On the left the loose bricks with their own faces, on the right the joined gable: its whole front, \
              painted red, is a single face without one line where the bricks met. Change the rows and the bricks.",
    variants: &["after joining and cutting, by itself"],
    settings: &[
        Setting::count("bricks", "Bricks in the bottom row", 9, 9, 11),
        Setting::count("rows", "Rows of bricks", 7, 6, 8),
        Setting::length("window", "Diameter of the round window", 16.0, 10.0, 18.0),
    ],
    build,
};

const LONG: f64 = 22.0;
const HIGH: f64 = 11.0;
const DEEP: f64 = 12.0;
/// The width of the door and the height of its straight sides.
const DOOR: f64 = 30.0;
const SIDES: f64 = 24.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bottom, rows) = (values.count("bricks")?, values.count("rows")?);
    let radius = values.number("window")? / 2.0;
    let width = f64::from(bottom) * LONG;
    stage.step("Bricks", "Rows of bricks, each row one brick shorter and set half a brick in: a stepped gable.");
    let mut bricks = Vec::new();
    let mut places = Vec::new();
    for row in 0..rows {
        for i in 0..bottom - row {
            let x = -width / 2.0 + (f64::from(i) + f64::from(row) / 2.0) * LONG;
            let z = f64::from(row) * HIGH;
            bricks.push(block(&mut stage.shapes, Vec3::new(x, 0.0, z), Vec3::new(x + LONG, DEEP, z + HIGH))?);
            places.push((row, i));
        }
    }
    let apart = width * 0.42;
    for (brick, &(row, i)) in bricks.iter().zip(&places) {
        // Loose: a little gap to every neighbour, so that each brick is seen by itself.
        let gap = Vec3::new((f64::from(i) - f64::from(bottom - row - 1) / 2.0) * 2.5, 0.0, f64::from(row) * 3.0);
        let loose = shifted(&mut stage.shapes, brick, gap + Vec3::new(-apart, -70.0, 0.0))?;
        let look = if (row + i) % 2 == 0 { Look::Copper } else { Look::Wood };
        stage.show(format!("Loose brick {}-{}", row + 1, i + 1), look, loose)?;
    }

    stage.step("Join", "All bricks are joined into one wall. Faces that lie in one plane and touch become one.");
    let all: Vec<&Body> = bricks.iter().collect();
    let wall = join(&stage.shapes, &all)?;
    let count = bricks.len() as f64;

    stage.step("Door and window", "A door with a round arch and a round window are cut through.");
    let openings = openings(&mut stage.shapes, radius, f64::from(rows) * HIGH)?;
    for (name, tool) in ["Door tool", "Window tool"].into_iter().zip(&openings) {
        stage.tool(name, tool.clone())?;
    }
    let finished = cut(&stage.shapes, &wall, &openings.iter().collect::<Vec<_>>())?;

    stage.step("The one front", "The front of the finished gable is one face; it is painted red.");
    let own = topology(&stage.shapes, &finished)?;
    let front = chosen(&stage.shapes, &own, |face| face.looks(-Vec3::Y) && face.centre.y.abs() < 1e-6)?;
    let rest: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !front.contains(face)).collect();
    let paint = shifted(&mut stage.shapes, &only(&finished, &own, &front)?, Vec3::new(apart, 70.0, 0.0))?;
    let other = shifted(&mut stage.shapes, &only(&finished, &own, &rest)?, Vec3::new(apart, 70.0, 0.0))?;
    stage.show("Front of the gable", Look::Red, paint)?;
    stage.show("Rest of the gable", Look::Copper, other)?;
    stage.proof("Front faces of the joined gable", front.len() as f64, "", 1.0);
    stage.note("Front faces of the loose bricks", count, "");
    stage.note("Faces of all loose bricks together", 6.0 * count, "");
    stage.note("Faces of the finished gable", own.faces.len() as f64, "");
    let door = DOOR * SIDES + PI * (DOOR / 2.0).powi(2) / 2.0;
    stage.proof("Area of the front", area(&own, &front), "mm²", count * LONG * HIGH - door - PI * radius * radius);
    Ok(())
}

fn openings(shapes: &mut Shapes, radius: f64, top: f64) -> Result<[Body; 2]> {
    let front = Frame { origin: Vec3::Y * -2.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let through = |shapes: &mut Shapes, outline| {
        let borders = [outline];
        let pull =
            Extrude { place: front, borders: &borders, start: -(DEEP + 4.0), end: 0.0, taper: [0.0; 2], solid: true };
        extrude(shapes, &pull)
    };
    let half = DOOR / 2.0;
    let door = border([
        line(at(-half, -2.0), at(half, -2.0))?,
        line(at(half, -2.0), at(half, SIDES))?,
        arc(at(0.0, SIDES), half, 0.0, PI),
        line(at(-half, SIDES), at(-half, -2.0))?,
    ]);
    let door = through(shapes, door)?;
    let window = border([arc(at(0.0, (SIDES + half + top) / 2.0 + 1.0), radius, 0.0, 2.0 * PI)]);
    Ok([door, through(shapes, window)?])
}

fn shifted(shapes: &mut Shapes, body: &Body, by: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
