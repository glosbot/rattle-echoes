// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A star-shaped hand knob: a flat star summed with a ball has soft lobes and round grips everywhere.

use crate::draw::{at, level, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Vec3, cut, join, measure, moved,
    solid::{minkowski, sphere},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "knob",
    name: "Star hand knob",
    about: "A star with flat sides is summed with a ball, which rounds every edge and tip so that it lies well in the \
            hand. A hub is joined under it, and a hole for a screw with a pocket for its hex head is cut through.",
    look_at: "Change the number of lobes and the radius of the ball. The star before the sum can be switched on.",
    variants: &["of a body with a ball (same as an offset with round edges)"],
    settings: &[
        Setting::count("lobes", "Lobes", 5, 4, 7),
        Setting::length("reach", "Radius of the tips of the star", 32.0, 26.0, 40.0),
        Setting::length("round", "Radius of the ball", 5.0, 2.0, 7.0),
        Setting::length("screw", "Diameter of the screw", 8.0, 5.0, 10.0),
    ],
    build,
};

/// Height of the flat star, and how far the hub stands out below.
const THICK: f64 = 8.0;
const HUB: f64 = 12.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lobes, reach) = (values.count("lobes")?, values.number("reach")?);
    let (round, screw) = (values.number("round")?, values.number("screw")?);

    stage.step("Star", "A flat star, 8 mm high.");
    let inner = reach * 0.62;
    let step = TAU / f64::from(lobes);
    let corners: Vec<Vec3> = (0..lobes)
        .flat_map(|i| {
            let a = step * f64::from(i);
            [(a, reach), (a + 0.5 * step, inner)]
        })
        .map(|(angle, far)| at(far * angle.cos(), far * angle.sin()))
        .collect();
    let star = raise(&mut stage.shapes, &level(0.0), &[polygon(&corners)?], THICK)?;
    stage.before("Star", star.clone())?;

    stage.step("Sum", "The star summed with a ball: faces move out, edges and corners become round.");
    let ball = sphere(&mut stage.shapes, Vec3::ZERO, round)?;
    stage.tool("Ball", ball.clone())?;
    let soft = minkowski(&mut stage.shapes, &star, &ball)?;
    let size = measure(&stage.shapes, &soft)?;
    stage.proof("Height of the sum", size.high.z - size.low.z, "mm", THICK + 2.0 * round);

    stage.step("Hub", "A round neck under the star.");
    let neck = rod(&mut stage.shapes, Vec3::Z * (-round - HUB), Vec3::Z * 1.0, inner * 0.55)?;
    let knob = join(&stage.shapes, &[&soft, &neck])?;

    stage.step("Screw", "A hole through, and a hexagon pocket in the top for the head of the screw.");
    let through = rod(&mut stage.shapes, Vec3::Z * (-60.0), Vec3::Z * 60.0, screw / 2.0 + 0.2)?;
    let flats = screw * 1.6;
    let hexagon: Vec<Vec3> = (0..6)
        .map(|i| {
            let a = PI / 3.0 * f64::from(i);
            at(a.cos(), a.sin()) * (flats / 3.0_f64.sqrt())
        })
        .collect();
    let floor = THICK + round - screw * 0.8;
    let pocket = raise(&mut stage.shapes, &level(floor), &[polygon(&hexagon)?], screw * 2.0)?;
    let knob = cut(&stage.shapes, &knob, &[&through, &pocket])?;

    stage.step("Screw in", "The screw with its hex head, lifted out.");
    let head: Vec<Vec3> = hexagon.iter().map(|p| *p * 0.96).collect();
    let head = raise(&mut stage.shapes, &level(floor), &[polygon(&head)?], screw * 0.7)?;
    let shaft = rod(&mut stage.shapes, Vec3::Z * (-round - HUB - 14.0), Vec3::Z * (floor + 1.0), screw / 2.0)?;
    let bolt: Body = join(&stage.shapes, &[&head, &shaft])?;
    let up = Matrix { origin: Vec3::Z * (screw * 4.0 + 20.0), ..Matrix::IDENTITY };
    let bolt = moved(&mut stage.shapes, &bolt, &up)?;
    stage.show("Knob", Look::Black, knob)?;
    stage.show("Screw", Look::Steel, bolt)
}
