// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bar of soap whose mould halves meet in a wavy surface that was drawn by hand.

use super::{shifted, turned_over, upwards};
use crate::draw::{arc, at, border, level, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3, cut, measure,
    mould::split_mould,
    solid::{End, Extrude, cone, cuboid, extrude},
    split::split_in_two as split,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "soap_bar",
    name: "Soap mould with a wavy seam",
    about: "The walls of this soap stand upright, so the halves of its mould may meet at any height. Instead of the \
            flat line that the step would find, a wavy surface of one's own divides the block and gives the soap a \
            wavy seam.",
    look_at: "The soap floats over the lower half, its two colours meet where the halves do. Change the height of the \
              waves; the faces of both halves follow.",
    variants: &["along a surface of one's own", "block divided into its two halves around a part"],
    settings: &[
        Setting::length("wave", "Height of the waves", 6.0, 2.0, 9.0),
        Setting::length("seam", "Height of the seam above the bottom", 14.0, 11.0, 17.0),
        Setting::length("lift", "Height of the soap above the mould", 45.0, 32.0, 55.0),
    ],
    build,
};

/// The height of the soap, and the half sizes of the block.
const HIGH: f64 = 28.0;
const BLOCK: Vec3 = Vec3::new(55.0, 37.0, 24.0);
/// Half the length of one wave piece.
const PIECE: f64 = 20.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wave, seam) = (values.number("wave")?, values.number("seam")?);
    let lift = values.number("lift")?;

    stage.step("Soap", "A bar of 90 by 56 mm with round ends, 28 mm high.");
    let outline = rounded_rectangle(at(-45.0, -28.0), at(45.0, 28.0), 20.0)?;
    let soap = raise(&mut stage.shapes, &level(0.0), &[outline], HIGH)?;
    stage.before("Soap before the mould", soap.clone())?;

    stage.step("Own parting surface", "Arcs drawn from the side and pulled across the whole block form a wave.");
    let surface = waves(&mut stage.shapes, seam, wave)?;
    stage.tool("Wavy surface", surface.clone())?;

    stage.step("Halves", "The block without the soap is divided by the wave.");
    let found = upwards(stage, &soap)?;
    let middle = Frame { origin: Vec3::Z * (HIGH / 2.0), ..Frame::WORLD };
    let block = cuboid(&mut stage.shapes, &middle, BLOCK * 2.0)?;
    let halves = split_mould(&mut stage.shapes, &found, &block, Some(&surface))?;
    let volume = |shapes: &Shapes, body: &Body| Ok::<_, echoes_kernel::Error>(measure(shapes, body)?.volume);
    let filled =
        volume(&stage.shapes, &halves.front)? + volume(&stage.shapes, &halves.back)? + volume(&stage.shapes, &soap)?;
    stage.proof("The two halves and the soap", filled, "mm³", 8.0 * BLOCK.x * BLOCK.y * BLOCK.z);
    let mut holes = Vec::new();
    let mut pins = Vec::new();
    for (x, y) in [(-48.0, -30.0), (48.0, 30.0)] {
        holes.push(peg(&mut stage.shapes, at(x, y), [seam - 14.0, seam + 13.0])?);
        pins.push(peg(&mut stage.shapes, at(x, y), [seam - 14.0, seam + 9.0])?);
    }
    let holes: Vec<&Body> = holes.iter().collect();
    let lower = cut(&stage.shapes, &halves.back, &holes)?;
    let upper = cut(&stage.shapes, &halves.front, &holes)?;
    let [under, over] = split(&stage.shapes, &soap, &surface)?;
    stage.show("Lower half", Look::Aluminium, lower)?;
    stage.show("Guide pins", Look::Brass, crate::draw::together(&pins)?)?;
    // Turned over around the seam, so that both cavities look up
    let way = Vec3::new(2.0 * BLOCK.x + 14.0, 0.0, 2.0 * seam);
    let front = turned_over(&mut stage.shapes, &upper, way)?;
    stage.show("Upper half", Look::Steel, front)?;

    stage.step("Lift out", "The soap, in two colours that show which half formed which side.");
    let up = Vec3::Z * lift;
    let under = shifted(&mut stage.shapes, &under, up)?;
    stage.show("Soap, lower side", Look::Green, under)?;
    let over = shifted(&mut stage.shapes, &over, up)?;
    stage.show("Soap, upper side", Look::Yellow, over)?;
    Ok(())
}

/// An upright round pin.
fn peg(shapes: &mut Shapes, place: Vec3, z: [f64; 2]) -> Result<Body> {
    let end = |z: f64| End { centre: place + Vec3::Z * z, radius: 3.0 };
    cone(shapes, end(z[0]), end(z[1]))
}

/// A surface from arcs that bend up and down in turn, from left to right beyond the block.
fn waves(shapes: &mut Shapes, seam: f64, wave: f64) -> Result<Body> {
    // An arc over a piece of 2 * PIECE that rises by `wave`
    let radius = (PIECE * PIECE + wave * wave) / (2.0 * wave);
    let half = (PIECE / radius).asin();
    // From right to left, so that the surface looks up: the upper half is the one that it looks to.
    let pieces = (0..3).rev().map(|i| {
        let x = -2.0 * PIECE + 2.0 * PIECE * f64::from(i);
        let up = i % 2 == 0;
        let centre = at(x, seam + if up { wave - radius } else { radius - wave });
        let middle = if up { PI / 2.0 } else { -PI / 2.0 };
        if up {
            arc(centre, radius, middle - half, middle + half)
        } else {
            arc(centre, radius, middle + half, middle - half)
        }
    });
    let outline = [border(pieces)];
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    extrude(shapes, &Extrude { place, borders: &outline, start: -45.0, end: 45.0, taper: [0.0; 2], solid: false })
}
