// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lithophane: a picture as a plate that is thick where the picture is dark.

use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Result, Vec3, cut, measure, moved,
    solid::{Floor, Heights, Pixels, heights_facets, picture_heights},
    turn,
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "heights_lithophane",
    name: "Lithophane of a sailing boat",
    about: "A picture of a boat before hills, computed dot by dot, turned into a table of heights: white becomes thin, \
            black thick. Held against the light, the plate shows the picture. It stands in a wooden frame.",
    look_at: "The relief on the face of the plate is the picture: the sun is a shallow hole, the dark sails are thick. \
              Switch the inversion off and the plate is thick where the picture is bright.",
    variants: &["from the grey values of a picture"],
    settings: &[
        Setting::count("dots", "Dots across the picture", 90, 60, 120),
        Setting::length("relief", "Height from white to black", 2.2, 1.4, 3.0),
        Setting::switch("invert", "Thick where the picture is dark", true),
    ],
    build,
};

/// The size of the picture on the plate.
const WIDE: f64 = 100.0;
const HIGH: f64 = 70.0;
/// The thinnest place of the plate.
const THINNEST: f64 = 1.0;

/// The brightness of the picture at a place: x from 0 to 1 to the right, y from 0 to 1 upwards.
fn picture(x: f64, y: f64) -> f64 {
    let sun = (x - 0.74).hypot((y - 0.73) * 0.7);
    if sun < 0.1 {
        return 1.0;
    }
    let horizon = 0.36;
    let hills = horizon + 0.14 * (-((x - 0.2) / 0.17).powi(2)).exp() + 0.08 * (-((x - 0.9) / 0.14).powi(2)).exp();
    // The boat: a hull and two sails
    let hull = (0.32..0.62).contains(&x) && (0.22..0.29).contains(&y) && (x - 0.47).abs() < 0.12 + 0.4 * (y - 0.22);
    let big = (0.31..0.78).contains(&y) && x <= 0.47 && x > 0.47 - 0.19 * (0.78 - y) / 0.47;
    let small = (0.31..0.66).contains(&y) && x >= 0.485 && x < 0.485 + 0.14 * (0.66 - y) / 0.35;
    let mast = (0.29..0.8).contains(&y) && (x - 0.4775).abs() < 0.007;
    if hull || mast {
        0.05
    } else if big || small {
        0.2
    } else if y < horizon {
        0.45 + 0.6 * (y - 0.18).max(0.0) + 0.05 * (y * 90.0).sin()
    } else if y < hills {
        0.35
    } else {
        0.62 + 0.3 * (y - horizon)
    }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (across, relief) = (values.count("dots")? as usize, values.number("relief")?);
    let pitch = WIDE / (across - 1) as f64;
    let up = (HIGH / pitch).round() as usize + 1;
    let grey: Vec<f64> = (0..up)
        .flat_map(|row| (0..across).map(move |column| (row, column)))
        .map(|(row, column)| {
            let (x, y) = (column as f64 / (across - 1) as f64, 1.0 - row as f64 / (up - 1) as f64);
            picture(x, y).clamp(0.0, 1.0)
        })
        .collect();

    stage.step("Picture", format!("{across} x {up} dots of grey, computed, read from the top row down."));
    let rows = picture_heights(across, up, Pixels::Shade(&grey), relief, values.is_on("invert")?)?;
    stage.step("Plate", "Each dot is a height. The floor lies 1 mm below the lowest one: the thinnest place.");
    let table = Heights { rows: &rows, cell: [pitch, pitch], floor: Floor::Below(THINNEST), centred: false };
    let flat = heights_facets(&mut stage.shapes, &table)?;
    let lowest = rows.iter().flatten().fold(f64::INFINITY, |a, &h| a.min(h));
    let mut sum = 0.0;
    for pair in rows.windows(2) {
        for i in 0..across - 1 {
            sum += (pair[0][i] + pair[0][i + 1] + pair[1][i] + pair[1][i + 1]) / 4.0 - (lowest - THINNEST);
        }
    }
    let volume = measure(&stage.shapes, &flat)?.volume;
    stage.proof("Volume of the plate", volume, "mm³", sum * pitch * pitch);
    stage.before("Plate lying", flat.clone())?;

    // Upright, its floor at the back, the picture looking to the front
    let height = (up - 1) as f64 * pitch;
    let stand = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, FRAC_PI_2)?;
    let lifted = moved(&mut stage.shapes, &flat, &stand)?;
    stage.show("Plate", Look::White, lifted)?;

    stage.step("Frame", "A wooden frame that holds the plate, on a foot.");
    let ring = {
        let outer = block(&mut stage.shapes, Vec3::new(-6.0, -5.0, -6.0), Vec3::new(WIDE + 6.0, 4.0, height + 6.0))?;
        let inner = block(&mut stage.shapes, Vec3::new(0.0, -20.0, 0.0), Vec3::new(WIDE, 20.0, height))?;
        cut(&stage.shapes, &outer, &[&inner])?
    };
    stage.show("Frame", Look::Wood, ring)?;
    let foot = block(&mut stage.shapes, Vec3::new(-10.0, -18.0, -12.0), Vec3::new(WIDE + 10.0, 14.0, -6.0))?;
    stage.show("Foot", Look::Black, foot)
}
