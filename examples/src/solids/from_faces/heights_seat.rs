// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A stool with a shaped seat: a smooth surface through a table of heights, cut to a rounded outline.

use crate::draw::{at, dots, level, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3, common, measure,
    solid::{Floor, Heights, heights_smooth},
};

pub(super) const EXAMPLE: Example = Example {
    key: "heights_seat",
    name: "Stool with a shaped seat",
    about: "A seat hollowed for the two sit bones, with a raised front and back. Its top is one smooth surface of \
            degree 3 through a small table of heights, with a flat floor and upright walls, cut to a rounded outline.",
    look_at: "The dots are the heights of the table: the surface goes through every one. Deepen the hollows or raise the \
              back.",
    variants: &["smooth surface through a table of heights"],
    settings: &[
        Setting::length("hollow", "Depth of the two hollows", 12.0, 4.0, 16.0),
        Setting::length("back", "Rise at the back", 16.0, 4.0, 24.0),
        Setting::count("points", "Heights along each side", 9, 7, 13),
    ],
    build,
};

const WIDTH: f64 = 340.0;
const DEPTH: f64 = 280.0;
/// The floor of the seat; the legs end there.
const UNDER: f64 = 420.0;
/// The top of the plain seat above the floor.
const PLATE: f64 = 34.0;

fn seat_height(x: f64, y: f64, hollow: f64, back: f64) -> f64 {
    let (u, v) = (x / (WIDTH / 2.0), y / (DEPTH / 2.0));
    let bone = |side: f64| (-((u - side * 0.45).powi(2) / 0.12 + (v - 0.1).powi(2) / 0.25)).exp();
    let rise = back * ((v + 0.1) / 1.1).max(0.0).powi(2);
    let front = 5.0 * (-((v + 1.0) / 0.5).powi(2)).exp();
    UNDER + PLATE - hollow * (bone(-1.0) + bone(1.0)) + rise + front + 5.0 * u * u
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (hollow, back) = (values.number("hollow")?, values.number("back")?);
    let count = values.count("points")? as usize;
    let cell = [WIDTH / (count - 1) as f64, DEPTH / (count - 1) as f64];
    let rows: Vec<Vec<f64>> = (0..count)
        .map(|j| {
            let y = -DEPTH / 2.0 + cell[1] * j as f64;
            (0..count).map(|i| seat_height(-WIDTH / 2.0 + cell[0] * i as f64, y, hollow, back)).collect()
        })
        .collect();

    stage.step("Table", format!("{count} rows of {count} heights of the seat."));
    let places: Vec<Vec3> = (0..count)
        .flat_map(|j| (0..count).map(move |i| (i, j)))
        .map(|(i, j)| Vec3::new(-WIDTH / 2.0 + cell[0] * i as f64, -DEPTH / 2.0 + cell[1] * j as f64, rows[j][i]))
        .collect();
    let marks = dots(&mut stage.shapes, &places, 7.0)?;
    stage.tool("Heights of the table", marks)?;

    stage.step("Surface", "One surface through all of them, with walls and a floor: a solid of six faces.");
    let table = Heights { rows: &rows, cell, floor: Floor::At(UNDER), centred: true };
    let blank = heights_smooth(&mut stage.shapes, &table)?;
    stage.note("Volume of the blank", measure(&stage.shapes, &blank)?.volume, "mm³");
    stage.before("Blank with square corners", blank.clone())?;

    stage.step("Outline", "Only what lies inside a rectangle with round corners of 80 mm stays.");
    let border =
        rounded_rectangle(at(-WIDTH / 2.0 + 8.0, -DEPTH / 2.0 + 8.0), at(WIDTH / 2.0 - 8.0, DEPTH / 2.0 - 8.0), 80.0)?;
    let punch = raise(&mut stage.shapes, &level(UNDER - 20.0), &[border], PLATE + back + 80.0)?;
    let seat = common(&stage.shapes, &[&blank, &punch])?;
    stage.show("Seat", Look::Wood, seat)?;

    stage.step("Legs", "Four round legs under the floor of the seat, leaning a little outwards.");
    for (name, sx, sy) in
        [("front left", -1.0, -1.0), ("front right", 1.0, -1.0), ("back left", -1.0, 1.0), ("back right", 1.0, 1.0)]
    {
        let top = Vec3::new(sx * 105.0, sy * 85.0, UNDER);
        let leg = rod(&mut stage.shapes, Vec3::new(sx * 145.0, sy * 120.0, 0.0), top, 17.0)?;
        stage.show(format!("Leg {name}"), Look::Black, leg)?;
    }
    Ok(())
}
