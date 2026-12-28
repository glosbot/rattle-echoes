// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gear beside the cavity that casts it: the cavity is larger, because the plastic shrinks.

use super::{turned_over, upwards};
use crate::draw::{at, circle, level, polygon, raise, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3, join, measure,
    mould::{allow_shrinkage, split_mould},
    solid::cuboid,
    topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "gear_shrink",
    name: "Gear and its larger cavity",
    about: "Plastic shrinks while it cools down, so the cavity of a mould is made larger than the gear it casts. The \
            shrinkage can differ between the height and the other two directions. It is shown much larger than for a \
            real plastic.",
    look_at: "The finished gear stands on the left, its cavity on the right. Make the two shares different and compare \
              the width and the depth of the cavity with the gear.",
    variants: &["larger by the shrinkage, evenly or not", "block divided into its two halves around a part"],
    settings: &[
        Setting::factor("across", "Shrinkage across, in percent", 12.0, 1.0, 15.0),
        Setting::factor("along", "Shrinkage in height, in percent", 25.0, 1.0, 30.0),
        Setting::count("teeth", "Number of teeth", 14, 9, 20),
    ],
    build,
};

/// The height of the toothed disc and of the hub on top of it.
const DISC: f64 = 10.0;
const HUB: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let across = values.number("across")? / 100.0;
    let along = values.number("along")? / 100.0;
    let teeth = values.count("teeth")?;

    stage.step(
        "Gear",
        format!("A disc with {teeth} teeth, a hub and a bore. This is what has to come out of the mould."),
    );
    let gear = gear(&mut stage.shapes, teeth)?;
    let small = measure(&stage.shapes, &gear)?.volume;
    stage.show("Gear", Look::Blue, gear.clone())?;

    stage.step(
        "Shrinkage",
        format!(
            "Every length of the mould is larger: by {:.0} percent across and {:.0} percent in height.",
            across * 100.0,
            along * 100.0
        ),
    );
    let faces = topology(&stage.shapes, &gear)?;
    let grown = allow_shrinkage(&mut stage.shapes, &gear, &faces, &Frame::WORLD, [across, across, along])?;
    let large = measure(&stage.shapes, &grown)?.volume;
    let factor = 1.0 / ((1.0 - across) * (1.0 - across) * (1.0 - along));
    stage.proof("Volume of the cavity", large, "mm³", small * factor);
    stage.note("Volume of the gear", small, "mm³");
    stage.tool("Gear in the size of the mould", grown.clone())?;

    stage.step("Cavity", "A block around the larger gear, divided into its halves. The upper half holds the teeth.");
    let found = upwards(stage, &grown)?;
    let size = Vec3::new(84.0, 84.0, 2.0 * ((DISC + HUB) / (1.0 - along) + 6.0));
    let block = cuboid(&mut stage.shapes, &Frame::WORLD, size)?;
    let halves = split_mould(&mut stage.shapes, &found, &block, None)?;
    // Turned over so that the cavity looks up, and placed beside the gear.
    let way = Vec3::new(90.0, 0.0, size.z / 2.0);
    let front = turned_over(&mut stage.shapes, &halves.front, way)?;
    stage.show("Cavity half", Look::Aluminium, front)?;
    Ok(())
}

/// The gear stands with its lower face at the height 0.
fn gear(shapes: &mut Shapes, teeth: u32) -> Result<Body> {
    let mut corners = Vec::new();
    for tooth in 0..teeth {
        for (share, radius) in [(0.0, 24.0), (0.2, 30.0), (0.45, 30.0), (0.65, 24.0)] {
            let angle = TAU * (f64::from(tooth) + share) / f64::from(teeth);
            corners.push(at(radius * angle.cos(), radius * angle.sin()));
        }
    }
    let outline = [polygon(&corners)?, round_hole(Vec3::ZERO, 6.0)];
    let disc = raise(shapes, &level(0.0), &outline, DISC)?;
    let ring = [circle(Vec3::ZERO, 14.0), round_hole(Vec3::ZERO, 6.0)];
    let hub = raise(shapes, &level(DISC), &ring, HUB)?;
    join(shapes, &[&disc, &hub])
}
