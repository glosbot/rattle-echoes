// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A flower pot with a wavy outline and the saucer that fits under it, both shelled from a solid of that outline.

use super::{back_half, chosen};
use crate::draw::{at, border, level, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    face::{OwnWall, Shell, shell},
    measure, moved,
    sketch::Border,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "planter",
    name: "Wavy flower pot with saucer",
    about: "A solid with a wavy outline becomes a pot: the top is taken away, the floor gets a thicker wall than the \
            flank. A low solid of the same outline, shelled outwards this time, becomes the saucer that fits under it.",
    look_at: "The flank is a free spline surface, and the skin of the shell stays at the same distance from it in \
              every wave. The pot is lifted out of its saucer. Make the waves deeper or the floor thicker.",
    variants: &[
        "flat faces, one or more openings",
        "spline faces",
        "inwards, outwards, both",
        "a different thickness for single faces",
    ],
    settings: &[
        Setting::length("wall", "Thickness of the wall", 1.6, 1.2, 2.4),
        Setting::length("floor", "Thickness of the floor", 4.0, 2.5, 6.0),
        Setting::length("wave", "Depth of the waves", 1.8, 1.0, 2.4),
    ],
    build,
};

/// Mean radius of the outline, the number of waves and the heights of the pot and of the saucer.
const RADIUS: f64 = 22.0;
const WAVES: u32 = 6;
const HIGH: f64 = 36.0;
const LOW: f64 = 7.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wall, floor, wave) = (values.number("wall")?, values.number("floor")?, values.number("wave")?);
    let outline = wavy(RADIUS, wave)?;

    stage.step("Solid", format!("The wavy outline, pushed up by {HIGH} mm."));
    let solid = raise(&mut stage.shapes, &level(0.0), std::slice::from_ref(&outline), HIGH)?;
    stage.before("Solid of the pot", solid.clone())?;

    stage.step(
        "Pot",
        format!("The top is taken away. The flank becomes {wall} mm thick and the floor {floor} mm, both inwards."),
    );
    let pot = hollowed(stage, &solid, HIGH, [wall, 0.0], floor)?;
    let base = measure(&stage.shapes, &solid)?.volume;
    let room = base - measure(&stage.shapes, &pot)?.volume;
    stage.note("Room for soil", room, "mm³");

    stage.step(
        "Saucer",
        "The same outline, only a few millimetres high, with walls that grow outwards: the pot fits into it.",
    );
    let low = raise(&mut stage.shapes, &level(0.0), &[outline], LOW)?;
    let saucer = hollowed(stage, &low, LOW, [0.0, wall], wall)?;
    let saucer = placed(stage, &saucer, Vec3::ZERO)?;
    stage.show("Saucer", Look::Copper, saucer)?;

    stage.step("Lift the pot out", "The pot floats above its saucer. Beside it, the back half of the same pot.");
    let half = back_half(&mut stage.shapes, &pot)?;
    // The outline is alike on both sides of the cut.
    let whole = measure(&stage.shapes, &pot)?.volume;
    stage.proof("Volume of half the pot", measure(&stage.shapes, &half)?.volume, "mm³", whole / 2.0);
    let lifted = placed(stage, &pot, Vec3::Z * (LOW + 14.0))?;
    stage.show("Pot", Look::Green, lifted)?;
    let half = placed(stage, &half, Vec3::new(2.0 * RADIUS + 14.0, 0.0, 0.0))?;
    stage.show("Pot, cut open", Look::Yellow, half)
}

/// Shells a prism of the outline from its top, with the floor as thick as asked.
fn hollowed(stage: &mut Stage, solid: &Body, top: f64, [inside, outside]: [f64; 2], floor: f64) -> Result<Body> {
    let (parts, mouth) = chosen(&stage.shapes, solid, |c| (c.z - top).abs() < 0.1)?;
    let (_, bottom) = chosen(&stage.shapes, solid, |c| c.z.abs() < 0.1)?;
    let grows = if inside > 0.0 { [floor, 0.0] } else { [0.0, floor] };
    let others: Vec<OwnWall> =
        bottom.iter().map(|&face| OwnWall { face, inside: grows[0], outside: grows[1] }).collect();
    let step = Shell { open: &mouth, inside, outside, others: &others, ..Shell::default() };
    shell(&mut stage.shapes, solid, &parts, &step)
}

fn placed(stage: &mut Stage, body: &Body, place: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: place, ..Matrix::IDENTITY })
}

/// A closed spline through points on a circle whose radius swings out and in.
fn wavy(radius: f64, depth: f64) -> Result<Border> {
    let count = 4 * WAVES;
    let point = |number: u32| {
        let angle = TAU * f64::from(number) / f64::from(count);
        let reach = radius + depth * (f64::from(WAVES) * angle).cos();
        at(reach * angle.cos(), reach * angle.sin())
    };
    let spline = Spline::through_closed(&(0..count).map(point).collect::<Vec<_>>()).map_err(Error::refused)?;
    let (start, end) = spline.domain();
    Ok(border([Segment { curve: Curve::Spline(spline.into()), start, end }]))
}
