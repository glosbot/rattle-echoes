// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small keypad: faceted keys on a metal plate with countersunk screw holes.

use super::bevel;
use crate::draw::{at, block, level, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Vec3, cut, edge::BevelSize, measure, moved};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "keypad",
    name: "Keypad with faceted keys",
    about: "A small keypad. Every key is a plain block whose eight upper edges are bevelled, so that three bevels meet \
            in each upper corner and a flat triangle closes it. The front edge gets two distances, a long slope for the \
            finger. The plate under the keys has one bevel all around and countersinks for its screws.",
    look_at: "The grey block on the right is a key before the bevels. Look at the upper corners of the keys, and at the \
              plate's edge, where one bevel runs around straight and round pieces. Make the front slope longer.",
    variants: &[
        "same distance on both sides, straight edge",
        "circle: rim of a pin or hole",
        "two distances",
        "chain of edges that go on into each other",
        "corner of three, flat faces",
        "two bevels that meet in a mitre",
    ],
    settings: &[
        Setting::length("key", "Bevel of the key edges", 1.5, 0.5, 2.0),
        Setting::length("slope", "Front slope, measured on top", 4.0, 2.0, 5.0),
        Setting::length("plate", "Bevel around the plate", 2.0, 1.0, 2.5),
        Setting::length("sink", "Bevel at the screw holes", 1.2, 0.5, 1.5),
    ],
    build,
};

/// A key and its height, the distance from one key to the next, and the margin of the plate.
const KEY: f64 = 17.0;
const HIGH: f64 = 9.0;
const PITCH: f64 = 18.5;
const MARGIN: f64 = 11.0;
/// The plate: its side, thickness and the radius of its corners, and the radius of the screw holes.
const PLATE: f64 = 76.0;
const THICK: f64 = 6.0;
const CORNER: f64 = 10.0;
const HOLE: f64 = 1.7;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (size, slope) = (values.number("key")?, values.number("slope")?);
    let (rim, sink) = (values.number("plate")?, values.number("sink")?);

    stage.step("Plate", "A square plate with round corners and four holes for its screws.");
    let shapes = &mut stage.shapes;
    let outline = rounded_rectangle(at(0.0, 0.0), at(PLATE, PLATE), CORNER)?;
    let mut plate = raise(shapes, &level(0.0), &[outline], THICK)?;
    for (x, y) in [(7.0, 7.0), (PLATE - 7.0, 7.0), (PLATE - 7.0, PLATE - 7.0), (7.0, PLATE - 7.0)] {
        let drill = rod(shapes, Vec3::new(x, y, -1.0), Vec3::new(x, y, THICK + 1.0), HOLE)?;
        plate = cut(shapes, &plate, &[&drill])?;
    }
    stage.before("Plate with sharp edges", plate.clone())?;

    stage.step(
        "Bevel the plate",
        format!("{rim} mm around the whole top edge, and {sink} mm at the mouth of each hole, for a screw head."),
    );
    let shapes = &mut stage.shapes;
    let top = |p: Vec3| (p.z - THICK).abs() < 0.01;
    let mouth = |p: Vec3| top(p) && p.x > 4.0 && p.x < PLATE - 4.0 && p.y > 4.0 && p.y < PLATE - 4.0;
    let around = |p: Vec3| top(p) && !mouth(p);
    let before = measure(shapes, &plate)?.volume;
    let groups = [(&around as &dyn Fn(Vec3) -> bool, BevelSize::Equal(rim)), (&mouth, BevelSize::Equal(sink))];
    let plate = bevel(shapes, &plate, &top, &groups)?;
    // Each bevel is a triangle that runs along the edge; on a round way its middle is a third further in or out.
    let straight = 4.0 * (PLATE - 2.0 * CORNER) * rim * rim / 2.0;
    let round = 2.0 * PI * (CORNER - rim / 3.0) * rim * rim / 2.0;
    let holes = 4.0 * 2.0 * PI * (HOLE + sink / 3.0) * sink * sink / 2.0;
    let lost = before - measure(shapes, &plate)?.volume;
    stage.proof("Material that the plate loses", lost, "mm³", straight + round + holes);
    stage.show("Plate", Look::Aluminium, plate)?;

    stage.step("Key blocks", "A key is a block of 17 x 17 x 9 mm; the bottom row has one wide key.");
    let shapes = &mut stage.shapes;
    let small = block(shapes, Vec3::ZERO, Vec3::new(KEY, KEY, HIGH))?;
    let wide = block(shapes, Vec3::ZERO, Vec3::new(KEY + 2.0 * PITCH, KEY, HIGH))?;

    stage.step(
        "Bevel the keys",
        format!(
            "{size} mm at the upright edges and at the back and side edges on top; {slope} mm by {} mm at the front.",
            slope * 0.6
        ),
    );
    let upright = |p: Vec3| (p.z - HIGH / 2.0).abs() < 0.01;
    let front = |p: Vec3| (p.z - HIGH).abs() < 0.01 && p.y.abs() < 0.01;
    let other = |p: Vec3| (p.z - HIGH).abs() < 0.01 && p.y.abs() > 0.01;
    let up = |centre: Vec3| (centre.z - HIGH).abs() < 0.01;
    let shapes = &mut stage.shapes;
    let long = BevelSize::Two { first: slope, second: slope * 0.6, flipped: false };
    let equal = BevelSize::Equal(size);
    let groups = [(&upright as &dyn Fn(Vec3) -> bool, equal), (&other, equal), (&front, long)];
    let key = bevel(shapes, &small, &up, &groups)?;
    let bar = bevel(shapes, &wide, &up, &groups)?;
    for row in 1..3u32 {
        for column in 0..3u32 {
            let place = Vec3::new(MARGIN + PITCH * f64::from(column), MARGIN + PITCH * f64::from(row), THICK);
            let body = placed(stage, &key, place)?;
            let (name, look) = match (row, column) {
                (2, 0) => ("Key 1", Look::Red),
                (2, 1) => ("Key 2", Look::White),
                (2, _) => ("Key 3", Look::White),
                (_, 0) => ("Key 4", Look::White),
                (_, 1) => ("Key 5", Look::White),
                _ => ("Key 6", Look::White),
            };
            stage.show(name, look, body)?;
        }
    }
    let body = placed(stage, &bar, Vec3::new(MARGIN, MARGIN, THICK))?;
    stage.show("Wide key", Look::Blue, body)?;

    stage.step("Sharp key beside it", "One key block as it was, to compare.");
    let body = placed(stage, &small, Vec3::new(PLATE + 9.0, MARGIN, 0.0))?;
    stage.show("Key block with sharp edges", Look::Grey, body)?;
    let body = placed(stage, &key, Vec3::new(PLATE + 9.0, MARGIN + 1.5 * PITCH, 0.0))?;
    stage.show("The same key, bevelled", Look::White, body)
}

fn placed(stage: &mut Stage, body: &Body, place: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: place, ..Matrix::IDENTITY })
}
