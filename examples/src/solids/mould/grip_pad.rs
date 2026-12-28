// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The mould of a hand grip whose parting line goes up and down.

use super::{shifted, turned_over, upwards};
use crate::draw::{arc, at, border, line, polygon, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3, intersect, measure,
    mould::{parting_surface, split_mould},
    solid::{Extrude, cuboid, extrude},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "grip_pad",
    name: "Mould for a grip with a stepped underside",
    about: "The underside of this grip is lower in the middle than at its ends. The halves of its mould cannot meet in \
            a flat plane: the parting line climbs and falls with the underside, and the parting surface leads it \
            straight out to the sides of the block.",
    look_at: "Follow the orange line around the floating grip: it goes down, runs low and climbs again. The top of the \
              lower half has the same steps. Change the dip and see all of them move.",
    variants: &[
        "parting line and surface that go up and down",
        "parting lines of a part",
        "block divided into its two halves around a part",
    ],
    settings: &[
        Setting::length("dip", "How far the middle lies below the ends", 9.0, 3.0, 12.0),
        Setting::length("wide", "Width of the grip", 32.0, 24.0, 40.0),
        Setting::length("lift", "Height of the grip above the mould", 35.0, 22.0, 50.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (dip, wide) = (values.number("dip")?, values.number("wide")?);
    let lift = values.number("lift")?;

    stage.step("Grip", "A bar with round ends; its underside steps down to the middle.");
    let grip = grip(&mut stage.shapes, dip, wide / 2.0)?;
    stage.before("Grip before the mould", grip.clone())?;

    stage.step("Parting line", "The faces underneath look down, all others are formed by the upper half.");
    let found = upwards(stage, &grip)?;
    let edges = || found.lines.iter().flat_map(|line| &line.edges);
    let curves: Vec<_> = edges().map(|(edge, _)| found.topology.edges[*edge as usize].curve.clone()).collect();
    // The line is the outline of the underside: two round ends, two level pieces and two slopes on each side.
    let half = wide / 2.0;
    let slope = (18.0f64 * 18.0 + dip * dip).sqrt();
    let expected = 2.0 * PI * half + 2.0 * (2.0 * (32.0 - 30.0) + 2.0 * slope + 24.0);
    stage.proof(
        "Length of the parting line",
        edges().map(|(edge, _)| found.topology.edges[*edge as usize].length).sum(),
        "mm",
        expected,
    );

    stage.step("Parting surface", "From every piece of the line a face leads straight outwards.");
    let size = Vec3::new(130.0, wide + 26.0, 44.0);
    let middle = Frame { origin: Vec3::new(0.0, 0.0, 7.0), ..Frame::WORLD };
    let block = cuboid(&mut stage.shapes, &middle, size)?;
    let surface = parting_surface(&mut stage.shapes, &found, &block)?;
    stage.tool("Parting surface", surface)?;

    stage.step("Halves", "The block is divided along the surface and the part.");
    let halves = split_mould(&mut stage.shapes, &found, &block, None)?;
    let volume = |shapes: &Shapes, body: &Body| Ok::<_, echoes_kernel::Error>(measure(shapes, body)?.volume);
    let filled =
        volume(&stage.shapes, &halves.front)? + volume(&stage.shapes, &halves.back)? + volume(&stage.shapes, &grip)?;
    stage.proof("The two halves and the grip", filled, "mm³", size.x * size.y * size.z);
    stage.show("Lower half", Look::Aluminium, halves.back)?;
    let front = turned_over(&mut stage.shapes, &halves.front, Vec3::new(size.x + 14.0, 0.0, 14.0))?;
    stage.show("Upper half", Look::Steel, front)?;

    stage.step("Lift out", "The grip and its parting line, lifted out of the lower half.");
    let up = Vec3::Z * lift;
    let floating = shifted(&mut stage.shapes, &found.body, up)?;
    stage.show("Grip", Look::Blue, floating)?;
    let ring = wires(&mut stage.shapes, &curves, 1.4)?;
    let ring = shifted(&mut stage.shapes, &ring, up)?;
    stage.mark("Parting line", ring)?;
    Ok(())
}

/// Seen from above a bar with round ends, seen from the side a profile whose underside has two slopes.
fn grip(shapes: &mut Shapes, dip: f64, half: f64) -> Result<Body> {
    let side = [
        at(-56.0, dip),
        at(-30.0, dip),
        at(-12.0, 0.0),
        at(12.0, 0.0),
        at(30.0, dip),
        at(56.0, dip),
        at(56.0, dip + 8.0),
        at(30.0, dip + 14.0),
        at(-30.0, dip + 14.0),
        at(-56.0, dip + 8.0),
    ];
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let borders = [polygon(&side)?];
    let profile =
        extrude(shapes, &Extrude { place, borders: &borders, start: -25.0, end: 25.0, taper: [0.0; 2], solid: true })?;
    let plan = border([
        line(at(-32.0, -half), at(32.0, -half))?,
        arc(at(32.0, 0.0), half, -FRAC_PI_2, FRAC_PI_2),
        line(at(32.0, half), at(-32.0, half))?,
        arc(at(-32.0, 0.0), half, FRAC_PI_2, 3.0 * FRAC_PI_2),
    ]);
    let tall = crate::draw::raise(shapes, &crate::draw::level(-5.0), &[plan], 45.0)?;
    intersect(shapes, &profile, &tall)
}
