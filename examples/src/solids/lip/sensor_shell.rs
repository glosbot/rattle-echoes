// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The two halves of a small sensor housing that close along a lip and a groove.

use super::shared::{Round, enlarged, shared_volume, strip_volume, with_groove, with_lip};
use crate::draw::{at, level, raise, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Matrix, Result, Vec3, cut, measure, moved, plastic::Lip};

pub(super) const EXAMPLE: Example = Example {
    key: "sensor_shell",
    name: "Sensor housing in two halves",
    about: "A small housing for a temperature sensor. The lower half has a lip along the inner edge of its rim, the \
            upper half a matching groove. So the halves cannot slide against each other and no straight gap leads inside.",
    look_at: "The upper half lies turned over beside the lower one: see the lip on one and the groove in the other. The \
              piece on the left is a slice through the closed joint, five times as large. Change the room around the lip.",
    variants: &["lip along a rim", "groove for a lip, with clearance"],
    settings: &[
        Setting::length("width", "Width of the lip", 2.0, 1.2, 2.4),
        Setting::length("height", "Height of the lip", 3.0, 1.5, 4.0),
        Setting::angle("draft", "Lean of the free side", 3.0, 0.0, 8.0),
        Setting::length("beside", "Room beside the lip", 0.3, 0.0, 0.5),
        Setting::length("below", "Room above the lip", 0.5, 0.0, 1.0),
    ],
    build,
};

/// The size of the housing, the radius of its corners, the walls, and the heights of both halves.
const SIZE: [f64; 2] = [56.0, 42.0];
const CORNER: f64 = 10.0;
const WALL: f64 = 4.0;
const SPLIT: f64 = 14.0;
const TOP: f64 = 25.0;
const FLOOR: f64 = 2.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, height) = (values.number("width")?, values.number("height")?);
    let (draft, beside, below) = (values.angle("draft")?, values.number("beside")?, values.number("below")?);
    let own = Lip { outside: false, edges: None, width, height, draft };
    let [a, b] = SIZE;
    let (low, high) = (at(-a / 2.0, -b / 2.0), at(a / 2.0, b / 2.0));
    let inset = Vec3::new(WALL, WALL, 0.0);

    stage
        .step("Two shells", format!("Rounded boxes of {a} x {b} mm with walls of {WALL} mm, open towards each other."));
    let outline = rounded_rectangle(low, high, CORNER)?;
    let inner = rounded_rectangle(low + inset, high - inset, CORNER - WALL)?;
    let whole = raise(&mut stage.shapes, &level(0.0), std::slice::from_ref(&outline), SPLIT)?;
    let hollow = raise(&mut stage.shapes, &level(FLOOR), std::slice::from_ref(&inner), SPLIT)?;
    let lower = cut(&stage.shapes, &whole, &[&hollow])?;
    let whole = raise(&mut stage.shapes, &level(SPLIT), &[outline], TOP - SPLIT)?;
    let hollow = raise(&mut stage.shapes, &level(SPLIT - 1.0), &[inner], TOP - FLOOR - SPLIT + 1.0)?;
    let upper = cut(&stage.shapes, &whole, &[&hollow])?;
    // Slits in the lid let the air reach the sensor.
    let mut slits = Vec::new();
    for x in [-12.0, -4.0, 4.0, 12.0] {
        let slit = rounded_rectangle(at(x - 1.5, -9.0), at(x + 1.5, 9.0), 1.4)?;
        slits.push(raise(&mut stage.shapes, &level(TOP - 5.0), &[slit], 7.0)?);
    }
    let upper = cut(&stage.shapes, &upper, &slits.iter().collect::<Vec<_>>())?;
    stage.before("Lower half without lip", lower.clone())?;
    // The upper half is turned over and put down beside the lower one.
    let flip = Matrix { x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z, origin: Vec3::new(a + 10.0, 0.0, TOP) };
    let turned = moved(&mut stage.shapes, &upper, &flip)?;
    stage.before("Upper half without groove", turned)?;

    stage.step("Lip", format!("{width} mm wide and {height} mm high along the inner edge of the lower rim."));
    let with = with_lip(&mut stage.shapes, &lower, SPLIT, &own)?;
    let opening = Round(a - 2.0 * WALL, b - 2.0 * WALL, CORNER - WALL);
    let added = measure(&stage.shapes, &with)?.volume - measure(&stage.shapes, &lower)?.volume;
    stage.proof("Plastic in the lip", added, "mm³", strip_volume(opening, 1.0, width, height, draft));
    stage.tool("The lip alone", cut(&stage.shapes, &with, &[&lower])?)?;

    stage.step("Groove", format!("The upper rim loses the same strip, {beside} mm wider and {below} mm deeper."));
    let fitted = with_groove(&mut stage.shapes, &upper, SPLIT, &own, [beside, below])?;
    let taken = measure(&stage.shapes, &upper)?.volume - measure(&stage.shapes, &fitted)?.volume;
    let wider = width + beside / draft.cos();
    stage.proof("Plastic taken by the groove", taken, "mm³", strip_volume(opening, 1.0, wider, height + below, draft));
    let shared = shared_volume(&stage.shapes, &with, &fitted)?;
    stage.proof("Room that both halves want when closed", shared, "mm³", 0.0);

    stage.step("Board", "A circuit board rests on the floor of the lower half, with the sensor on it.");
    let board = rounded_rectangle(at(-17.0, -11.0), at(17.0, 11.0), 2.0)?;
    let holes = [board, round_hole(at(-13.0, -7.0), 1.6), round_hole(at(13.0, 7.0), 1.6)];
    let board = raise(&mut stage.shapes, &level(FLOOR), &holes, 1.6)?;
    let top = FLOOR + 1.6;
    let chip = rounded_rectangle(at(-6.0, -5.0), at(3.0, 4.0), 0.5)?;
    let chip = raise(&mut stage.shapes, &level(top), &[chip], 2.0)?;
    let sensor = rod(&mut stage.shapes, Vec3::new(10.0, -4.0, top), Vec3::new(10.0, -4.0, top + 5.0), 3.0)?;
    let cell = rod(&mut stage.shapes, Vec3::new(-11.0, 4.0, top), Vec3::new(-11.0, 4.0, top + 7.0), 3.5)?;
    stage.show("Lower half", Look::Blue, with.clone())?;
    let turned = moved(&mut stage.shapes, &fitted, &flip)?;
    stage.show("Upper half, turned over", Look::White, turned)?;
    stage.show("Board", Look::Green, board)?;
    stage.show("Chip", Look::Black, chip)?;
    stage.show("Sensor and cell", Look::Aluminium, together(&[sensor, cell])?)?;

    stage.step("Slice", "The closed joint at a side wall, cut out and made five times as large.");
    let x = a / 2.0;
    let window = [Vec3::new(x - WALL, -1.0, SPLIT - 2.5), Vec3::new(x, 1.0, SPLIT + 6.0)];
    let slices = enlarged(&mut stage.shapes, &[&with, &fitted], window, 5.0, Vec3::new(-a / 2.0 - 20.0, -6.0, 0.0))?;
    stage.show("Slice of the lower half", Look::Blue, slices[0].clone())?;
    stage.show("Slice of the upper half", Look::White, slices[1].clone())
}
