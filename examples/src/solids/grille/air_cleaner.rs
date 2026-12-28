// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The front of a room air cleaner: turned slots that draw the air onto a folded filter.

use super::facing;
use crate::draw::{at, polygon, raise, rectangle, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3, cut, measure,
    plastic::{Grid, Grille, Opening, grille, openings},
    sketch,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "air_cleaner",
    name: "Air inlet of a room air cleaner",
    about: "A standing air cleaner draws air through its front onto a folded filter. The front plate has a field of \
            long slots, all set at a slant: they hide the filter from a straight look and still let much air in.",
    look_at: "The front plate stands beside the housing; hang it in with the switch. Turn the slots from 0 to 90 \
              degrees and see how the field fills anew.",
    variants: &["slots, turned"],
    settings: &[
        Setting::angle("slant", "Turn of the slots", 40.0, 0.0, 90.0),
        Setting::length("length", "Length of a slot", 34.0, 20.0, 60.0),
        Setting::length("width", "Width of a slot", 6.0, 4.0, 8.0),
        Setting::switch("on", "Hang the front in", false),
    ],
    build,
};

/// Width, height and depth of the housing, its wall and the thickness of the front.
const WIDTH: f64 = 220.0;
const HEIGHT: f64 = 320.0;
const DEPTH: f64 = 90.0;
const WALL: f64 = 6.0;
const PLATE: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, width) = (values.number("length")?, values.number("width")?);
    let slant = values.angle("slant")?;

    stage.step("Housing", "An open box with round corners. Its front waits for the filter and the front plate.");
    let shapes = &mut stage.shapes;
    let outer = rounded_rectangle(at(-WIDTH / 2.0, 0.0), at(WIDTH / 2.0, HEIGHT), 30.0)?;
    let back = facing(Vec3::new(0.0, DEPTH, 0.0));
    let block = raise(shapes, &back, &[outer], DEPTH)?;
    let inner = rounded_rectangle(at(-WIDTH / 2.0 + WALL, WALL), at(WIDTH / 2.0 - WALL, HEIGHT - WALL), 30.0 - WALL)?;
    // From the front, down to the back wall.
    let room = raise(shapes, &facing(Vec3::new(0.0, DEPTH - WALL, 0.0)), &[inner], DEPTH)?;
    let case = cut(shapes, &block, &[&room])?;
    stage.show("Housing", Look::White, case)?;

    stage.step("Filter", "Paper folded to and fro, so that a small box holds a large area.");
    let fold = folded(WIDTH / 2.0 - 32.0)?;
    let low = Frame { origin: Vec3::Z * 32.0, ..Frame::WORLD };
    let paper = raise(&mut stage.shapes, &low, &[fold], HEIGHT - 64.0)?;
    stage.show("Filter paper", Look::Green, paper)?;
    for (name, z) in [("Lower filter frame", 26.0), ("Upper filter frame", HEIGHT - 32.0)] {
        // A flat ring around the paper, open so that one sees the folds.
        let outer = rectangle(at(-84.0, 24.0), at(84.0, 76.0))?;
        let inner = polygon(&[at(-79.0, 28.0), at(-79.0, 72.0), at(79.0, 72.0), at(79.0, 28.0)])?;
        let level = Frame { origin: Vec3::Z * z, ..Frame::WORLD };
        let ring = raise(&mut stage.shapes, &level, &[outer, inner], 6.0)?;
        stage.show(name, Look::Black, ring)?;
    }

    stage.step("Front plate", format!("A plate of {PLATE} mm that fits the opening of the housing."));
    let shift = if values.is_on("on")? { 0.0 } else { WIDTH + 25.0 };
    let place = facing(Vec3::new(shift, -PLATE, 0.0));
    let outline = rounded_rectangle(at(-WIDTH / 2.0, 0.0), at(WIDTH / 2.0, HEIGHT), 30.0)?;
    let low = facing(Vec3::new(shift, 0.0, 0.0));
    let plate = raise(&mut stage.shapes, &low, std::slice::from_ref(&outline), PLATE)?;
    stage.before("Front without slots", plate.clone())?;
    let before = measure(&stage.shapes, &plate)?.volume;

    stage.step(
        "Slots",
        format!("Slots of {length} x {width} mm with round ends, turned by {} degrees.", slant.to_degrees().round()),
    );
    // The rows are turned with the slots: a step along a slot, and one across it.
    let grid = Grid { start: at(0.0, HEIGHT / 2.0), step: [length + 6.0, width + 5.0], shifted: true, turn: slant };
    let slots = Grille { opening: Opening::Slot { length, width }, grid, margin: 18.0, depth: None };
    let outline = [outline];
    let count = openings(&outline, &slots)?.len() as f64;
    let front = grille(&mut stage.shapes, &plate, &place, &outline, &slots)?;
    let area = (length - width) * width + PI * width * width / 4.0;
    let removed = before - measure(&stage.shapes, &front)?.volume;
    stage.note("Slots", count, "");
    stage.proof("Material cut out", removed, "mm³", count * area * PLATE);
    stage.note("Free way for the air", count * area, "mm²");
    stage.show("Front plate", Look::Aluminium, front)?;
    Ok(())
}

/// The outline of the folded paper seen from above: a zigzag of equal thickness.
fn folded(half: f64) -> Result<sketch::Border> {
    let folds = 16;
    let point = |i: u32, shift: f64| {
        let y = if i.is_multiple_of(2) { 30.0 } else { 70.0 };
        at(-half + 2.0 * half * f64::from(i) / f64::from(folds), y + shift)
    };
    let front = (0..=folds).map(|i| point(i, -1.5));
    let rear = (0..=folds).rev().map(|i| point(i, 1.5));
    polygon(&front.chain(rear).collect::<Vec<_>>())
}
