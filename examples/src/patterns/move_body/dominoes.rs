// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Falling dominoes: one domino is made, every other one is a copy of it, turned and moved to where it is now.

use crate::draw::{at, block, level, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Matrix, Result, Shapes, Vec3, measure, moved, pattern::copies, turn};

pub(super) const EXAMPLE: Example = Example {
    key: "dominoes",
    name: "Falling dominoes",
    about: "A row of dominoes is just running over. Only one is made, standing at the start. The others are copies: \
            those that still stand are only shifted along the row, those that fall are also turned about their front \
            edge, each just so far that it leans on the next one.",
    look_at: "The yellow domino is the one that is made. Let more of them fall, change the space between them and turn \
              the whole row on the table.",
    variants: &["copy", "by a matrix, around an axis"],
    settings: &[
        Setting::count("count", "Dominoes", 14, 8, 20),
        Setting::count("fallen", "How many have started to fall", 8, 0, 8),
        Setting::length("space", "From one domino to the next", 34.0, 28.0, 46.0),
        Setting::angle("row", "Turn of the row on the table", 32.0, 0.0, 60.0),
    ],
    build,
};

/// Thickness along the row, width and height of a domino.
const THICK: f64 = 10.0;
const WIDE: f64 = 34.0;
const HIGH: f64 = 66.0;

/// The turn of each domino, from the first one, when `fallen` of them lean. The last one that leans touches the first
/// one that stands; every one behind touches the one ahead with its upper front edge.
fn leans(count: u32, fallen: u32, space: f64) -> Vec<f64> {
    let mut angles = vec![0.0_f64; count as usize];
    for k in (0..fallen.min(count - 1) as usize).rev() {
        let ahead = angles[k + 1];
        angles[k] = ahead + ((space * ahead.cos() - THICK) / HIGH).asin();
    }
    angles
}

/// A domino standing with its back face at x = 0, and its dots on both faces.
fn domino(shapes: &mut Shapes) -> Result<(Body, Body)> {
    let outline = rounded_rectangle(at(0.0, -WIDE / 2.0), at(THICK, WIDE / 2.0), 2.0)?;
    let tile = raise(shapes, &level(0.0), &[outline], HIGH)?;
    let mut dots = Vec::new();
    for (face, out) in [(0.0, -0.4), (THICK, 0.4)] {
        for (y, z) in [(-8.0, 55.0), (8.0, 45.0), (-8.0, 22.0), (0.0, 16.0), (8.0, 10.0)] {
            let from = Vec3::new(face - out, y, z);
            dots.push(rod(shapes, from, from + Vec3::X * (2.0 * out), 3.4)?);
        }
        dots.push(block(shapes, Vec3::new(face - 0.4, -13.0, 32.0), Vec3::new(face + 0.4, 13.0, 34.0))?);
    }
    Ok((tile, together(&dots)?))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, fallen) = (values.count("count")?, values.count("fallen")?);
    let (space, row) = (values.number("space")?, values.angle("row")?);

    stage.step("One domino", "A rounded tile with dots on both faces, standing at the start of the row.");
    let (tile, dots) = domino(&mut stage.shapes)?;

    stage.step(
        "Where each one stands",
        format!("{count} places {space} mm apart. The first {fallen} are turned about their front edge at the table."),
    );
    let angles = leans(count, fallen, space);
    let along = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, -row)?;
    let length = space * f64::from(count - 1) + THICK;
    let mut places = Vec::new();
    for (k, angle) in angles.iter().enumerate() {
        // Turned about the edge at the front, then shifted along the row, and the row turned on the table.
        let tip = turn(&Axis { origin: Vec3::X * THICK, direction: Vec3::Y }, *angle)?;
        let way = Matrix { origin: Vec3::X * (space * k as f64 - length / 2.0), ..Matrix::IDENTITY };
        places.push(tip.then(&way).then(&along));
    }

    stage.step("Copies", "The tile and its dots are copied to all places; the first copy stays yellow.");
    let tiles = copies(&mut stage.shapes, &tile, &places)?;
    let dots = copies(&mut stage.shapes, &dots, &places)?;
    let one = measure(&stage.shapes, &tile)?.volume;
    let first = measure(&stage.shapes, &tiles[0])?;
    let lean = angles[0];
    // The middle of a leaning domino, from the angle alone.
    let height = THICK / 2.0 * lean.sin() + HIGH / 2.0 * lean.cos();
    stage.proof("Height of the middle of the first domino", first.centre.z, "mm", height);
    stage.note("Lean of the first domino", lean.to_degrees(), "deg");
    let mut volume = 0.0;
    for body in &tiles {
        volume += measure(&stage.shapes, body)?.volume;
    }
    stage.proof("Volume of all dominoes", volume, "mm³", f64::from(count) * one);
    stage.show("The first domino", Look::Yellow, tiles[0].clone())?;
    stage.show("Dominoes", Look::Black, together(&tiles[1..])?)?;
    stage.show("Dots", Look::White, together(&dots)?)?;

    stage.step("Table", "A wooden board under the row, turned with it.");
    let half = length / 2.0 + 40.0;
    let outline = rounded_rectangle(at(-half, -55.0), at(half, 55.0), 12.0)?;
    let board = raise(&mut stage.shapes, &level(-12.0), &[outline], 12.0)?;
    let board = moved(&mut stage.shapes, &board, &along)?;
    stage.show("Board", Look::Wood, board)
}
