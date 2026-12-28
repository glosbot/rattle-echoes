// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The two halves of a mould for a curved phone back: its surface is made larger until it cuts the whole block.

use super::longer;
use crate::draw::{arc, at, block, border, rectangle, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec3, cut, join, measure, moved,
    solid::{Extrude, extrude},
    split::{Knife, split},
    surface::{Beyond, Cutter, Keep, trim},
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "mould_parting",
    name: "Mould for a phone back",
    about: "A mould block is parted along the curved back of a phone. The back alone is smaller than the block and could \
            not cut it, so its surface is first made larger on all four sides. Then it splits the block into a lower and \
            an upper half.",
    look_at: "Blue is the phone back, red is the added margin that reaches beyond the block. The halves are lifted apart. \
              With straight on, the margin leaves the arc along its slope; in its own shape it keeps curving.",
    variants: &["in its own shape, or straight on"],
    settings: &[
        Setting::choice("way", "Way of going on", &["straight on", "in its own shape"]),
        Setting::length("length", "Width of the added margin", 28.0, 22.0, 40.0),
        Setting::length("bulge", "Radius of the curved back", 75.0, 70.0, 140.0),
    ],
    build,
};

/// Length and width of the phone back, the wall of the block around it, and its lowest and highest height.
const LONG: f64 = 140.0;
const WIDE: f64 = 70.0;
const RIM: f64 = 15.0;
const LOW: f64 = -45.0;
const HIGH: f64 = 24.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, radius) = (values.number("length")?, values.number("bulge")?);
    let straight = values.choice("way")? == "straight on";
    let half = (WIDE / 2.0 / radius).asin();

    stage.step("Phone back", format!("An arc of radius {radius} mm across, pushed {LONG} mm along the phone."));
    let sheet = back(stage, radius, half)?;
    stage.before("Phone back alone", sheet.clone())?;
    let block = block(
        &mut stage.shapes,
        Vec3::new(-LONG / 2.0 - RIM, -WIDE / 2.0 - RIM, LOW),
        Vec3::new(LONG / 2.0 + RIM, WIDE / 2.0 + RIM, HIGH),
    )?;
    stage.before("Mould block", block.clone())?;

    stage.step("Larger", format!("All four edges go on by {length} mm, so the surface reaches past the block."));
    let larger = if straight {
        // The ends run along the phone; the sides then leave the arc along its slope
        let ends = longer(stage, &sheet, |p| (p.x.abs() - LONG / 2.0).abs() < 1e-6, length, Beyond::Surface)?;
        longer(stage, &ends, |p| p.x.abs() < 1e-6, length, Beyond::Straight)?
    } else {
        longer(stage, &sheet, |_| true, length, Beyond::Surface)?
    };
    let across = 2.0 * radius * half + 2.0 * length;
    let area = measure(&stage.shapes, &larger)?.area;
    stage.proof("Area of the larger surface", area, "mm²", (LONG + 2.0 * length) * across);
    stage.tool("Larger surface as it cuts", larger.clone())?;

    stage.step("Split", "The larger surface cuts the block all the way through, into two halves.");
    let mut halves = split(&mut stage.shapes, &block, Knife::Body { body: &larger, extend: false })?;
    if halves.len() != 2 {
        return Err(Error::broken("the surface did not part the block in two"));
    }
    halves.sort_by(|a, b| lowest(a).total_cmp(&lowest(b)));
    let under = measure(&stage.shapes, &halves[0])?.volume;
    stage.proof("Volume of the lower half", under, "mm³", volume_under(radius, half, straight));

    stage
        .step("Pins and sprue", "Four pins on the lower half fit holes in the upper one; plastic flows in from above.");
    let (lower, upper) = finish(stage, &halves[0], &halves[1], radius, half, straight)?;
    stage.show("Lower half", Look::Aluminium, lower)?;

    stage.step("Lift apart", "The surface and the upper half are lifted, to show what lies between them.");
    let outline = rectangle(at(-LONG / 2.0, -WIDE / 2.0), at(LONG / 2.0, WIDE / 2.0))?;
    let below = Frame::WORLD;
    let chains = [outline];
    let inside = Cutter::Sketch { place: &below, chains: &chains };
    let margin = trim(&mut stage.shapes, &larger, &[inside], &Keep::Front)?;
    let core = lifted(stage, &sheet, 62.0)?;
    let margin = lifted(stage, &margin, 62.0)?;
    let upper = lifted(stage, &upper, 140.0)?;
    stage.show("Phone back surface", Look::Blue, core)?;
    stage.show("Added margin", Look::Red, margin)?;
    stage.show("Upper half", Look::Steel, upper)
}

/// The curved back as a surface; its crown is at height 0.
fn back(stage: &mut Stage, radius: f64, half: f64) -> Result<Body> {
    let place = Frame { origin: -Vec3::X * (LONG / 2.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let across = border([arc(at(0.0, -radius), radius, FRAC_PI_2 - half, FRAC_PI_2 + half)]);
    let step = Extrude { place, borders: &[across], start: 0.0, end: LONG, taper: [0.0; 2], solid: false };
    extrude(&mut stage.shapes, &step)
}

/// The height of the parting surface at a distance from the middle line.
fn height(y: f64, radius: f64, half: f64, straight: bool) -> f64 {
    let y = y.abs();
    let on_arc = |y: f64| (radius * radius - y * y).sqrt() - radius;
    if straight && y > WIDE / 2.0 { on_arc(WIDE / 2.0) - (y - WIDE / 2.0) * half.tan() } else { on_arc(y) }
}

/// The volume of the block below the parting surface, from the area under its profile.
fn volume_under(radius: f64, half: f64, straight: bool) -> f64 {
    let edge = WIDE / 2.0 + RIM;
    // Area under the arc from the middle to y, above the floor of the block
    let under = |y: f64| {
        (y * (radius * radius - y * y).sqrt() + radius * radius * (y / radius).asin()) / 2.0 - (radius + LOW) * y
    };
    let area = if straight {
        let ends = [height(WIDE / 2.0, radius, half, true), height(edge, radius, half, true)];
        under(WIDE / 2.0) + RIM * ((ends[0] + ends[1]) / 2.0 - LOW)
    } else {
        under(edge)
    };
    2.0 * area * (LONG + 2.0 * RIM)
}

fn finish(
    stage: &mut Stage,
    lower: &Body,
    upper: &Body,
    radius: f64,
    half: f64,
    straight: bool,
) -> Result<(Body, Body)> {
    let (x, y) = (LONG / 2.0 + RIM / 2.0, WIDE / 2.0 + RIM / 2.0);
    let top = height(y, radius, half, straight);
    let (mut pins, mut holes) = (Vec::new(), Vec::new());
    for (x, y) in [(-x, -y), (x, -y), (-x, y), (x, y)] {
        let place = |z: f64| Vec3::new(x, y, z);
        pins.push(rod(&mut stage.shapes, place(top - 8.0), place(top + 11.0), 4.0)?);
        holes.push(rod(&mut stage.shapes, place(top - 9.0), place(top + 12.0), 4.4)?);
    }
    holes.push(rod(&mut stage.shapes, Vec3::Z * -10.0, Vec3::Z * (HIGH + 5.0), 5.0)?);
    let all: Vec<&Body> = std::iter::once(lower).chain(&pins).collect();
    let lower = join(&stage.shapes, &all)?;
    let holes: Vec<&Body> = holes.iter().collect();
    let upper = cut(&stage.shapes, upper, &holes)?;
    Ok((lower, upper))
}

fn lifted(stage: &mut Stage, body: &Body, by: f64) -> Result<Body> {
    let up = Matrix { origin: Vec3::Z * by, ..Matrix::IDENTITY };
    moved(&mut stage.shapes, body, &up)
}

fn lowest(body: &Body) -> f64 {
    body.mesh.points.iter().map(|p| p.z).fold(f64::INFINITY, f64::min)
}
