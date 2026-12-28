// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gear written in millimetres or in inches: the same triangles, other numbers, and the header says which.

use super::{body_of, file_of, mesh_volume, read, volume};
use crate::draw::{at, circle, level, polygon, raise, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Result, Shapes, Vec3, join, measure};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "gear_units",
    name: "Printed gear, inches or millimetres",
    about: "An STL file has no unit, only numbers. The gear is written in the chosen unit and the header names it. \
            A slicer that reads the numbers as millimetres gets an inch file 25.4 times too small: that tiny gear \
            stands beside the right one.",
    look_at: "Switch the unit to inches and look for the small gear beside the big one. The triangle count and the \
              file size stay the same, the numbers do not.",
    variants: &["write, binary"],
    settings: &[
        Setting::choice("unit", "Unit of the file", &["millimetres", "inches"]),
        Setting::count("teeth", "Teeth", 22, 12, 32),
        Setting::length("module", "Size of a tooth (module)", 3.0, 2.0, 4.0),
        Setting::length("thick", "Thickness", 10.0, 6.0, 16.0),
    ],
    build,
};

/// A gear whose first tooth points along x, turned on by `phase` teeth.
fn gear(shapes: &mut Shapes, teeth: u32, module: f64, thick: f64, phase: f64) -> Result<Body> {
    let pitch = module * f64::from(teeth) / 2.0;
    let (root, tip) = (pitch - 1.25 * module, pitch + module);
    let step = TAU / f64::from(teeth);
    // Each tooth: up one flank, along the narrow tip, down the other flank, and along the root.
    let corners: Vec<Vec3> = (0..teeth)
        .flat_map(|k| {
            [(root, -0.30), (pitch, -0.24), (tip, -0.12), (tip, 0.12), (pitch, 0.24), (root, 0.30)].map(
                |(radius, part)| {
                    let angle = step * (f64::from(k) + part + phase);
                    at(radius * angle.cos(), radius * angle.sin())
                },
            )
        })
        .collect();
    let hub = root * 0.35;
    let mut plate = vec![polygon(&corners)?, round_hole(Vec3::ZERO, hub.min(8.0) * 0.6)];
    for k in 0..5 {
        let angle = TAU * f64::from(k) / 5.0;
        let spot = at(angle.cos(), angle.sin()) * (root * 0.62);
        plate.push(round_hole(spot, root * 0.2));
    }
    let disc = raise(shapes, &level(0.0), &plate, thick)?;
    let boss = [circle(Vec3::ZERO, hub.min(9.0)), round_hole(Vec3::ZERO, hub.min(8.0) * 0.6)];
    let boss = raise(shapes, &level(thick - 0.5), &boss, 6.5)?;
    join(shapes, &[&disc, &boss])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (teeth, module) = (values.count("teeth")?, values.number("module")?);
    let thick = values.number("thick")?;
    let inches = values.choice("unit")? == "inches";
    let (unit, size) = if inches { ("in", 25.4) } else { ("mm", 1.0) };

    stage.step("Draw the gear", format!("A gear with {teeth} teeth, module {module} mm, with a hub and five holes."));
    let body = gear(&mut stage.shapes, teeth, module, thick, 0.0)?;

    stage.step("Write the STL file", format!("The numbers in the file are in {unit}; the header says so."));
    let file = file_of(&stage.shapes, &body, unit, size)?;
    let triangles = read(&file)?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    let header = String::from_utf8_lossy(&file[..80]);
    let says = header.contains(&format!("units={unit}"));
    stage.proof("Header names the unit", f64::from(u8::from(says)), "", 1.0);
    stage.proof("Bytes: header and 50 per triangle", file.len() as f64, "bytes", 84.0 + 50.0 * triangles.len() as f64);
    let numbers = volume(&triangles);
    stage.note("Volume in the numbers of the file", numbers, "");
    stage.proof("Times the size of the unit cubed", numbers * size * size * size, "mm³", mesh_volume(&body));

    stage.step("Read it rightly", "The numbers times the size of the unit give the gear back.");
    let right = body_of(&mut stage.shapes, &body, &triangles, 1.0, size, Vec3::ZERO)?;
    stage.show("Gear from the file", Look::Brass, right)?;
    stage.note("Volume of the exact gear", measure(&stage.shapes, &body)?.volume, "mm³");

    stage.step(
        "Read it wrongly",
        "The same numbers taken as millimetres: right for millimetres, far too small for inches.",
    );
    let tip = module * (f64::from(teeth) / 2.0 + 1.0);
    let beside = Vec3::X * (tip + tip / size + 8.0);
    let naive = body_of(&mut stage.shapes, &body, &triangles, 1.0 / size, 1.0, beside)?;
    stage.show("The numbers as millimetres", Look::Red, naive)?;

    stage.step("The second gear", "A small wheel on an axle that meshes with the gear.");
    // The big gear has a tooth or a gap towards the small one; the small wheel takes the other.
    let phase = if teeth.is_multiple_of(2) { 0.5 } else { 0.0 };
    let small = gear(&mut stage.shapes, 12, module, thick, phase)?;
    let away = module * f64::from(teeth + 12) / 2.0;
    let small_file = file_of(&stage.shapes, &small, unit, size)?;
    let numbers = read(&small_file)?;
    let small = body_of(&mut stage.shapes, &small, &numbers, 1.0, size, -Vec3::X * away)?;
    stage.show("Small wheel", Look::Steel, small)?;
    Ok(())
}
