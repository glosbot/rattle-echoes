// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gearbox housing: one side of it is modelled, and mirrored into the whole casing in one step.

use crate::draw::{at, block, circle, polygon, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Result, Shapes, Vec3, cut, join, measure, pattern::mirrored};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "gear_housing",
    name: "Gearbox housing",
    about: "The casing of a small gearbox is the same on both sides of its middle. Only the side with one wall, two \
            bearing seats, ribs, a foot and half the flange is modelled. The mirror joins it to its image at once: \
            one solid, without a wall or a seam in the middle.",
    look_at: "Switch on the half that was modelled and compare. Make the walls thicker or the casing wider: both sides \
              change, because there is only one. The gears lie in the open casing.",
    variants: &["joined to the original in one step", "bodies at a plane", "bodies"],
    settings: &[
        Setting::length("half", "Half the width of the casing", 68.0, 55.0, 95.0),
        Setting::length("wall", "Thickness of the walls", 11.0, 8.0, 15.0),
        Setting::count("ribs", "Ribs below each bearing seat", 2, 1, 3),
    ],
    build,
};

/// Half the length, the height at which the shafts lie, and where they lie.
const LENGTH: f64 = 120.0;
const HEIGHT: f64 = 92.0;
const BIG: f64 = -40.0;
const SMALL: f64 = 46.0;

/// A cylinder that runs across the casing.
fn across(shapes: &mut Shapes, y: f64, from: f64, to: f64, radius: f64) -> Result<Body> {
    rod(shapes, Vec3::new(from, y, HEIGHT), Vec3::new(to, y, HEIGHT), radius)
}

fn half_casing(shapes: &mut Shapes, half: f64, wall: f64, ribs: u32) -> Result<Body> {
    let v = Vec3::new;
    let inner = half - wall;
    let shell = block(shapes, v(0.0, -LENGTH, 0.0), v(half, LENGTH, HEIGHT))?;
    let flange = block(shapes, v(0.0, -LENGTH - 13.0, HEIGHT - 11.0), v(half + 13.0, LENGTH + 13.0, HEIGHT))?;
    let mut parts = vec![shell, flange];
    let mut bores = Vec::new();
    for (y, seat, bore) in [(BIG, 38.0, 24.0), (SMALL, 29.0, 17.0)] {
        parts.push(across(shapes, y, inner - 3.0, half + 16.0, seat)?);
        bores.push(across(shapes, y, inner - 8.0, half + 24.0, bore)?);
        for k in 0..ribs {
            let way = y + 16.0 * (f64::from(k) - f64::from(ribs - 1) / 2.0);
            parts.push(block(shapes, v(half - 2.0, way - 3.0, 8.0), v(half + 11.0, way + 3.0, HEIGHT - 20.0))?);
        }
    }
    for y in [-LENGTH + 14.0, LENGTH - 14.0] {
        let foot = block(shapes, v(half - 4.0, y - 14.0, 0.0), v(half + 34.0, y + 14.0, 12.0))?;
        parts.push(foot);
        bores.push(rod(shapes, v(half + 21.0, y, -1.0), v(half + 21.0, y, 13.0), 6.0)?);
    }
    let body = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    // Open at the top, above the shafts nothing is left, and holes for the screws of the lid.
    bores.push(block(shapes, v(-1.0, -LENGTH + wall, wall), v(inner, LENGTH - wall, HEIGHT + 40.0))?);
    bores.push(block(shapes, v(-1.0, -LENGTH - 20.0, HEIGHT), v(half + 40.0, LENGTH + 20.0, HEIGHT + 50.0))?);
    for x in [half / 4.0, half - 8.0] {
        for y in [-LENGTH - 6.0, LENGTH + 6.0] {
            bores.push(rod(shapes, v(x, y, HEIGHT - 14.0), v(x, y, HEIGHT + 1.0), 4.0)?);
        }
    }
    cut(shapes, &body, &bores.iter().collect::<Vec<_>>())
}

/// A spur gear across the casing around one shaft, with a tooth at `phase` from the front to back direction.
fn gear(shapes: &mut Shapes, y: f64, pitch: f64, shaft: f64, phase: f64) -> Result<Body> {
    let teeth = (pitch / 2.0).round() as u32;
    let share = TAU / f64::from(teeth);
    let mut corners = Vec::new();
    for tooth in 0..teeth {
        let middle = phase + share * f64::from(tooth);
        for (radius, side) in [(pitch - 4.6, -0.33), (pitch + 3.6, -0.15), (pitch + 3.6, 0.15), (pitch - 4.6, 0.33)] {
            let angle = middle + side * share;
            corners.push(at(radius * angle.cos(), radius * angle.sin()));
        }
    }
    let mut borders = vec![polygon(&corners)?, round_hole(Vec3::ZERO, shaft + 0.1)];
    for k in 0..5 {
        let angle = TAU * f64::from(k) / 5.0;
        let way = at(angle.cos(), angle.sin()) * (pitch * 0.55);
        borders.push(round_hole(way, pitch * 0.17));
    }
    let place = Frame { origin: Vec3::new(-11.0, y, HEIGHT), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    raise(shapes, &place, &borders, 22.0)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (half, wall) = (values.number("half")?, values.number("wall")?);
    let ribs = values.count("ribs")?;

    stage.step("One side", "Floor, side wall, bearing seats, ribs, a foot and half the flange, open to the middle.");
    let side = half_casing(&mut stage.shapes, half, wall, ribs)?;
    stage.before("The side that was modelled", side.clone())?;

    stage.step("Mirror", "The side and its image at the middle plane become one body.");
    let middle = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let casing = mirrored(&mut stage.shapes, &side, &middle)?;
    let (one, both) = (measure(&stage.shapes, &side)?, measure(&stage.shapes, &casing)?);
    stage.proof("Volume of the casing", both.volume, "mm³", 2.0 * one.volume);
    stage.proof("Middle of the casing, left to right", both.centre.x, "mm", 0.0);
    stage.proof("Width of the casing", both.high.x - both.low.x, "mm", 2.0 * one.high.x);
    stage.show("Casing", Look::Green, casing)?;

    stage.step("Gears and shafts", "A large and a small gear in the middle, their shafts in the seats.");
    let big = gear(&mut stage.shapes, BIG, 56.0, 14.0, 0.0)?;
    let turned = PI + PI / 15.0;
    let small = gear(&mut stage.shapes, SMALL, 30.0, 10.0, turned)?;
    stage.show("Large gear", Look::Brass, big)?;
    stage.show("Small gear", Look::Yellow, small)?;
    let shapes = &mut stage.shapes;
    let slow = across(shapes, BIG, -half - 24.0, half + 52.0, 14.0)?;
    let fast = across(shapes, SMALL, -half - 24.0, half + 24.0, 10.0)?;
    stage.show("Shafts", Look::Steel, together(&[slow, fast])?)?;

    stage.step("Bearings", "A ring around each shaft in its seat, one side drawn and the other mirrored.");
    let mut rings = Vec::new();
    for (y, out, shaft) in [(BIG, 23.8, 14.1), (SMALL, 16.8, 10.1)] {
        let place = Frame { origin: Vec3::new(half - wall, y, HEIGHT), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        let ring = [circle(Vec3::ZERO, out), round_hole(Vec3::ZERO, shaft)];
        rings.push(raise(&mut stage.shapes, &place, &ring, wall + 14.0)?);
    }
    let rings = together(&rings)?;
    let other = echoes_kernel::moved(&mut stage.shapes, &rings, &echoes_kernel::mirror(&middle)?)?;
    stage.show("Bearings", Look::Black, rings)?;
    stage.show("Mirrored bearings", Look::Black, other)
}
