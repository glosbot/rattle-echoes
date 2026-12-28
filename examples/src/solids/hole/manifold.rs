// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A block with crossing oil channels: holes that go through, stop in the material, or end in another hole.

use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Vec3, cut,
    hole::{DRILL_TIP, Depth, Hole, Mouth, for_pipe, hole},
    moved, topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "manifold",
    name: "Hydraulic manifold",
    about: "A block that spreads oil from one long channel to several ports. Every channel is one hole step: the long one \
            goes through the whole block, the ports go down until they meet it, and two screw holes stop in the \
            material with the point that a drill leaves.",
    look_at: "The block is cut open beside the whole one, so that you see where each hole ends. Move the number of ports, \
              and switch the drill point off to get flat bottoms.",
    variants: &[
        "straight, to a depth, through all, up to a face",
        "with a counterbore",
        "with a drill tip of any angle",
    ],
    settings: &[
        Setting::count("ports", "Ports", 4, 2, 5),
        Setting::length("channel", "Diameter of the long channel", 12.0, 8.0, 16.0),
        Setting::length("screw_depth", "Depth of the screw holes", 15.0, 8.0, 19.0),
        Setting::switch("point", "Drill point at the bottom", true),
    ],
    build,
};

/// Length, depth and height of the block.
const SIZE: Vec3 = Vec3::new(150.0, 44.0, 44.0);
/// How high the axis of the long channel lies, and how much room the screws have at both ends.
const CHANNEL: f64 = 13.0;
const ENDS: f64 = 18.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (ports, channel) = (values.count("ports")?, values.number("channel")?);

    stage.step("Block", "The raw block, 150 x 44 x 44 mm.");
    let raw = block(&mut stage.shapes, Vec3::ZERO, SIZE)?;
    stage.before("Raw block", raw.clone())?;

    stage.step("Long channel", "One hole along the whole block. Through means: whatever the length is, it comes out.");
    let along = Axis { origin: Vec3::new(0.0, SIZE.y / 2.0, CHANNEL), direction: Vec3::X };
    let body = drilled(stage, &raw, &[along], &Hole::new(channel, Depth::Through))?;

    stage.step(
        "Ports",
        "Holes for G 1/4 pipe threads from above, each with a shallow counterbore for the seal. They end at the axis of the \
         long channel, so the oil gets through.",
    );
    let gap = (SIZE.x - 2.0 * ENDS) / f64::from(ports);
    let places: Vec<Axis> = (0..ports).map(|port| down(ENDS + gap * (f64::from(port) + 0.5))).collect();
    let mouth = Mouth::Bore { diameter: 19.0, depth: 2.5 };
    let port = Hole { mouth, tip: None, ..for_pipe("G 1/4", Depth::Shoulder(SIZE.z - CHANNEL))? };
    let body = drilled(stage, &body, &places, &port)?;

    stage.step(
        "Screw holes",
        "Two holes that stop in the material. A drill leaves a cone of 118 degrees at the bottom.",
    );
    let tip = values.is_on("point")?.then_some(DRILL_TIP);
    let blind = Hole { tip, ..Hole::new(6.8, Depth::Shoulder(values.number("screw_depth")?)) };
    let body = drilled(stage, &body, &[down(ENDS / 2.0), down(SIZE.x - ENDS / 2.0)], &blind)?;
    stage.show("Manifold", Look::Aluminium, body.clone())?;

    stage.step("Cut open", "The same block without its front half, moved to the front.");
    let front = block(&mut stage.shapes, -Vec3::new(1.0, 1.0, 1.0), Vec3::new(200.0, SIZE.y / 2.0, 100.0))?;
    let half = cut(&stage.shapes, &body, &[&front])?;
    let aside = Matrix { origin: Vec3::Y * -95.0, ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Manifold, cut open", Look::Blue, half)
}

/// A drill that enters the top of the block here, on its middle line.
fn down(x: f64) -> Axis {
    Axis { origin: Vec3::new(x, SIZE.y / 2.0, SIZE.z), direction: -Vec3::Z }
}

fn drilled(stage: &mut Stage, body: &Body, places: &[Axis], kind: &Hole) -> Result<Body> {
    let faces = topology(&stage.shapes, body)?;
    hole(&mut stage.shapes, body, &faces, places, kind)
}
