// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cylinder head gasket cut from sheet: bores, bolt holes, water holes and oil slots with exact arcs.

use super::{area, border_of, file_of, read};
use crate::draw::{arc, at, border, circle, level, line, polygon, raise, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Vec3, curve,
    sketch::Border,
    solid::{End, cone},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "head_gasket",
    name: "Cylinder head gasket",
    about: "The seal between an engine block and its head. It is cut from thin sheet, so it is a drawing: every bore, \
            bolt hole, water hole and oil slot is written into a DXF file with exact arcs. The gasket and the block \
            below it are both made from the outlines read back out of that file.",
    look_at: "The copper gasket floats above the block, and the bolts above the gasket. The green sheet in front is \
              what the file cuts: the gasket still lies in it. Change the number of cylinders: the holes of the block move \
              with them.",
    variants: &["write closed outlines with exact arcs"],
    settings: &[
        Setting::count("cylinders", "Cylinders in a row", 3, 1, 4),
        Setting::length("bore", "Bore of a cylinder", 52.0, 42.0, 56.0),
        Setting::switch("water", "Water holes", true),
        Setting::length("lift", "Gasket above the block", 22.0, 4.0, 40.0),
    ],
    build,
};

/// From one cylinder to the next, half the width, the radius of the corners, and of bolt and water holes.
const PITCH: f64 = 70.0;
const HALF: f64 = 46.0;
const CORNER: f64 = 12.0;
const BOLT: f64 = 5.0;
const WATER: f64 = 3.5;
/// Half the straight stretch and the radius of an oil slot.
const SLOT: f64 = 12.0;
const SLOT_END: f64 = 3.0;
/// The thickness of the sheet and the height of the block.
const SHEET: f64 = 1.5;
const BLOCK: f64 = 45.0;

/// A slot with round ends along y, clockwise: a hole.
fn slot(x: f64) -> Result<Border> {
    let (low, high) = (at(x, -SLOT), at(x, SLOT));
    Ok(border([
        line(at(x - SLOT_END, -SLOT), at(x - SLOT_END, SLOT))?,
        arc(high, SLOT_END, PI, 0.0),
        line(at(x + SLOT_END, SLOT), at(x + SLOT_END, -SLOT))?,
        arc(low, SLOT_END, TAU, PI),
    ]))
}

fn drawing(cylinders: u32, bore: f64, water: bool) -> Result<Vec<Border>> {
    let long = PITCH * f64::from(cylinders) + 30.0;
    let mut all = vec![rounded_rectangle(at(0.0, -HALF), at(long, HALF), CORNER)?];
    for i in 0..cylinders {
        let middle = 15.0 + PITCH * (f64::from(i) + 0.5);
        all.push(round_hole(at(middle, 0.0), bore / 2.0));
        if water {
            for (x, y) in [(-18.0, -35.0), (18.0, -35.0), (-18.0, 35.0), (18.0, 35.0)] {
                all.push(round_hole(at(middle + x, y), WATER));
            }
        }
    }
    for i in 0..=cylinders {
        for y in [-36.0, 36.0] {
            all.push(round_hole(at(15.0 + PITCH * f64::from(i), y), BOLT));
        }
    }
    all.push(slot(10.0)?);
    all.push(slot(long - 10.0)?);
    Ok(all)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (cylinders, bore) = (values.count("cylinders")?, values.number("bore")?);
    let (water, lift) = (values.is_on("water")?, values.number("lift")?);
    let long = PITCH * f64::from(cylinders) + 30.0;

    stage.step("Draw the gasket", format!("A plate of {long} by {} mm with {cylinders} bores.", 2.0 * HALF));
    let borders = drawing(cylinders, bore, water)?;

    stage.step("Write the DXF file", "One closed outline for the edge and one for each hole, arcs as bulges.");
    let file = file_of(&borders)?;
    let outlines = read(&file)?;
    let holes = f64::from(cylinders);
    let waters = if water { 4.0 * holes } else { 0.0 };
    let exact = long * 2.0 * HALF
        - (4.0 - PI) * CORNER * CORNER
        - holes * PI * bore * bore / 4.0
        - 2.0 * (holes + 1.0) * PI * BOLT * BOLT
        - waters * PI * WATER * WATER
        - 2.0 * (4.0 * SLOT * SLOT_END + PI * SLOT_END * SLOT_END);
    stage.note("Size of the file", file.len() as f64, "bytes");
    let count = 1.0 + holes + waters + 2.0 * (holes + 1.0) + 2.0;
    stage.proof("Outlines in the file", outlines.len() as f64, "", count);
    stage.proof("Area of the gasket in the file", outlines.iter().map(area).sum(), "mm²", exact);

    stage.step("The block", "The block gets the holes of the same file, so bores and bolt holes line up.");
    let cut = outlines.iter().map(|one| border_of(one, Vec3::ZERO)).collect::<Result<Vec<_>>>()?;
    let block = raise(&mut stage.shapes, &level(-BLOCK), &cut, BLOCK)?;
    stage.show("Engine block", Look::Aluminium, block)?;
    pistons(stage, cylinders, bore)?;

    stage.step("The gasket", "The outlines of the file, cut from sheet and laid over the block.");
    let gasket = raise(&mut stage.shapes, &level(lift), &cut, SHEET)?;
    stage.show("Gasket", Look::Copper, gasket)?;

    stage.step("Bolts", "One bolt over each bolt hole, ready to clamp the head down.");
    let bolts = bolts(stage, cylinders, lift + 24.0)?;
    stage.show("Bolts", Look::Steel, bolts.0)?;
    stage.show("Washers", Look::Brass, bolts.1)?;

    stage.step("What is left", "The sheet in front is what remains after cutting the edge along its line.");
    let shift = at(0.0, -2.0 * HALF - 30.0);
    let edge = border_of(&outlines[0], shift + Vec3::Z * -BLOCK)?;
    let window = border(edge.iter().rev().map(|(_, piece)| piece.reversed()));
    let stock = rounded_rectangle(at(-8.0, -HALF - 8.0) + shift, at(long + 8.0, HALF + 8.0) + shift, 4.0)?;
    let waste = raise(&mut stage.shapes, &level(-BLOCK), &[stock, flat(window)], SHEET)?;
    stage.show("Rest of the sheet", Look::Green, waste)?;
    let mut inner = Vec::new();
    for one in &outlines {
        inner.push(flat(border_of(one, shift)?));
    }
    let printed = raise(&mut stage.shapes, &level(-BLOCK), &inner, SHEET)?;
    stage.show("Cut piece still in the sheet", Look::Copper, printed)
}

/// The border in the plane of its sketch.
fn flat(one: Border) -> Border {
    border(one.iter().map(|(_, piece)| {
        let mut piece = piece.clone();
        match &mut piece.curve {
            curve::Curve::Line { origin, .. } => origin.z = 0.0,
            curve::Curve::Circle { frame, .. } => frame.origin.z = 0.0,
            _ => {}
        }
        piece
    }))
}

/// A piston in each bore, at different heights as on a crankshaft.
fn pistons(stage: &mut Stage, cylinders: u32, bore: f64) -> Result<()> {
    let mut all = Vec::new();
    for i in 0..cylinders {
        let middle = 15.0 + PITCH * (f64::from(i) + 0.5);
        let top = -4.0 - 16.0 * f64::from([0u32, 2, 1, 2][i as usize]) / 2.0;
        let radius = bore / 2.0 - 0.5;
        let end = |z: f64| End { centre: Vec3::new(middle, 0.0, z), radius };
        all.push(cone(&mut stage.shapes, end(-BLOCK + 1.0), end(top))?);
    }
    stage.show("Pistons", Look::Grey, together(&all)?)
}

/// Bolts with six-sided heads, and their washers.
fn bolts(stage: &mut Stage, cylinders: u32, height: f64) -> Result<(Body, Body)> {
    let (mut bolts, mut washers) = (Vec::new(), Vec::new());
    for i in 0..=cylinders {
        for y in [-36.0, 36.0] {
            let spot = Vec3::new(15.0 + PITCH * f64::from(i), y, 0.0);
            let corner = |k: u32| {
                let angle = TAU * f64::from(k) / 6.0 + FRAC_PI_2;
                spot + at(angle.cos(), angle.sin()) * 8.0
            };
            let end = |z: f64, radius: f64| End { centre: spot + Vec3::Z * z, radius };
            let head = raise(
                &mut stage.shapes,
                &level(height + 14.0),
                &[polygon(&(0..6).map(corner).collect::<Vec<_>>())?],
                6.0,
            )?;
            let shank = cone(&mut stage.shapes, end(height - 4.0, BOLT - 0.6), end(height + 14.0, BOLT - 0.6))?;
            bolts.push(echoes_kernel::join(&stage.shapes, &[&shank, &head])?);
            let ring = [circle(spot, 8.0), round_hole(spot, BOLT)];
            washers.push(raise(&mut stage.shapes, &level(height + 8.0), &ring, 1.5)?);
        }
    }
    Ok((together(&bolts)?, together(&washers)?))
}
