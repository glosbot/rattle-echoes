// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A shaft in a split bearing: the round faces that lie on each other, without the oil groove.

use crate::draw::{at, block, circle, level, polygon, raise, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Vec3, contact, cut, join, measure, moved};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "bearing",
    name: "Shaft in a split bearing",
    about: "The lower half of a plain bearing: a housing, a half shell of bronze with an oil groove, and the shaft that \
            rests in it. The operation finds where round faces lie on each other, once between shaft and shell and once \
            between shell and housing.",
    look_at: "The parts are pulled apart from bottom to top. The red trough under the shaft is what carries the shaft: the \
              oil groove is missing from it. The yellow one below is where the shell sits in the housing.",
    variants: &["common part of their faces, as a surface"],
    settings: &[
        Setting::length("shaft", "Diameter of the shaft", 40.0, 30.0, 50.0),
        Setting::length("length", "Length of the bearing", 56.0, 40.0, 70.0),
        Setting::length("groove", "Width of the oil groove", 8.0, 3.0, 14.0),
        Setting::length("lift", "Distance that the parts are pulled apart", 36.0, 26.0, 48.0),
    ],
    build,
};

/// The wall of the shell and the depth of its oil groove.
const WALL: f64 = 4.0;
const DEEP: f64 = 1.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, length) = (values.number("shaft")? / 2.0, values.number("length")?);
    let (groove, lift) = (values.number("groove")?, values.number("lift")?);
    let outer = radius + WALL;

    stage.step(
        "Housing",
        "The lower half of the bearing block with a half round seat for the shell, and two screw holes.",
    );
    let housing = housing(stage, outer, length)?;
    stage.show("Housing", Look::Grey, housing.clone())?;

    stage.step("Shell", "Half a tube of bronze. A groove runs around its inside and spreads the oil.");
    let shell = shell(stage, radius, length, groove)?;

    stage.step(
        "Shaft",
        "The shaft rests in the shell. It is as large as the bore, so that the faces lie on each other.",
    );
    let ends = Vec3::Y * (length / 2.0 + 22.0);
    let shaft = rod(&mut stage.shapes, -ends, ends, radius)?;
    stage.before("Assembled shell", shell.clone())?;
    stage.before("Assembled shaft", shaft.clone())?;

    stage.step("Where they touch", "The operation gives the common part of the faces of two bodies as a surface.");
    let carries = contact(&stage.shapes, &shaft, &shell)?;
    let sits = contact(&stage.shapes, &shell, &housing)?;
    let area = measure(&stage.shapes, &carries)?.area;
    stage.proof("Area that carries the shaft", area, "mm²", PI * radius * (length - groove));
    let area = measure(&stage.shapes, &sits)?.area;
    stage.proof("Area in which the shell sits", area, "mm²", PI * outer * length);

    stage.step("Pull them apart", "Each part goes up by one step more than the one below it.");
    let layers = [
        ("Shell to housing", Look::Yellow, sits, 1.0),
        ("Bearing shell", Look::Brass, shell, 2.0),
        ("Shaft to shell", Look::Red, carries, 3.0),
        ("Shaft", Look::Steel, shaft, 4.4),
    ];
    for (name, look, body, steps) in layers {
        let up = Matrix { origin: Vec3::Z * (steps * lift), ..Matrix::IDENTITY };
        let body = moved(&mut stage.shapes, &body, &up)?;
        stage.show(name, look, body)?;
    }
    Ok(())
}

/// A round bar along the y axis, as long as given and this much longer at both ends.
fn bar(stage: &mut Stage, radius: f64, length: f64) -> Result<Body> {
    let end = Vec3::Y * (length / 2.0);
    rod(&mut stage.shapes, -end, end, radius)
}

/// The block below the plane in which the bearing is split, with its feet.
fn housing(stage: &mut Stage, seat: f64, length: f64) -> Result<Body> {
    let half = length / 2.0;
    let body = block(&mut stage.shapes, Vec3::new(-seat - 8.0, -half, -seat - 8.0), Vec3::new(seat + 8.0, half, 0.0))?;
    let low = -seat - 8.0;
    let corners = [at(-seat - 30.0, -half), at(seat + 30.0, -half), at(seat + 30.0, half), at(-seat - 30.0, half)];
    let screws = [-1.0, 1.0].map(|side| round_hole(at(side * (seat + 19.0), 0.0), 5.0));
    let mut outline = vec![polygon(&corners)?];
    outline.extend(screws);
    let feet = raise(&mut stage.shapes, &level(low), &outline, 8.0)?;
    let whole = join(&stage.shapes, &[&body, &feet])?;
    let bore = bar(stage, seat, length + 4.0)?;
    cut(&stage.shapes, &whole, &[&bore])
}

/// The half shell below z = 0.
fn shell(stage: &mut Stage, radius: f64, length: f64, groove: f64) -> Result<Body> {
    let outer = bar(stage, radius + WALL, length)?;
    let bore = bar(stage, radius, length + 4.0)?;
    let ring = [circle(Vec3::ZERO, radius + DEEP), round_hole(Vec3::ZERO, radius - 2.0)];
    let place = echoes_kernel::Frame { origin: Vec3::Y * (groove / 2.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let ring = raise(&mut stage.shapes, &place, &ring, groove)?;
    let top = block(&mut stage.shapes, Vec3::new(-100.0, -100.0, 0.0), Vec3::new(100.0, 100.0, 100.0))?;
    cut(&stage.shapes, &outer, &[&bore, &ring, &top])
}
