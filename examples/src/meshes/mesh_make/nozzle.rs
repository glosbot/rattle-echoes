// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A printer nozzle as a file for printing it: the closed mesh of triangles at its real size.

use super::facets::{check, show};
use crate::draw::{block, level, polygon, raise};
use crate::meshes::mesh_boolean::facet::shifted;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, cut, join,
    solid::{End, cone},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "nozzle",
    name: "Glue nozzle as a print file",
    about: "A tiny nozzle for a glue dispenser, to be printed in metal. A print file holds nothing but triangles: the \
            kernel's closed mesh, checked here for holes, distance from the true shape and volume.",
    look_at: "Left the nozzle with its hex for the spanner, right its triangles, between them a copy cut open with the fine \
              outlet, all eight times as large. Change the outlet or the hex: every setting gives a closed mesh.",
    variants: &["within 0.002 mm, closed"],
    settings: &[
        Setting::factor("outlet", "Diameter of the outlet in mm", 0.2, 0.1, 0.4),
        Setting::factor("hex", "Width across the flats of the hex in mm", 2.2, 2.0, 2.6),
        Setting::factor("thread", "Diameter of the neck in mm", 1.6, 1.3, 1.8),
    ],
    build,
};

const FACTOR: f64 = 8.0;

/// The nozzle, `k` times its real size. Its tip points up so that one sees it.
fn nozzle(shapes: &mut Shapes, outlet: f64, hex: f64, thread: f64, k: f64) -> Result<Body> {
    let end = |z: f64, r: f64| End { centre: Vec3::Z * (z * k), radius: r * k };
    let neck = cone(shapes, end(0.0, thread / 2.0), end(1.6, thread / 2.0))?;
    let corner = hex / 3.0f64.sqrt() * k;
    let outline: Vec<Vec3> =
        (0..6).map(|i| TAU * f64::from(i) / 6.0).map(|a| Vec3::new(corner * a.cos(), corner * a.sin(), 0.0)).collect();
    let hexagon = raise(shapes, &level(1.4 * k), &[polygon(&outline)?], 0.9 * k)?;
    let tip = cone(shapes, end(2.1, hex * 0.36), end(3.0, 0.18 + outlet / 2.0))?;
    let body = join(shapes, &[&neck, &hexagon, &tip])?;
    let bore = cone(shapes, end(-0.3, 0.45), end(2.0, 0.45))?;
    let funnel = cone(shapes, end(1.9, 0.45), end(2.7, outlet / 2.0))?;
    let fine = cone(shapes, end(2.5, outlet / 2.0), end(3.3, outlet / 2.0))?;
    let inside = join(shapes, &[&bore, &funnel, &fine])?;
    cut(shapes, &body, &[&inside])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (outlet, hex, thread) = (values.number("outlet")?, values.number("hex")?, values.number("thread")?);
    stage.step("Nozzle", "A neck, a hex and a conical tip are joined; the bore narrows to the fine outlet.");
    let small = nozzle(&mut stage.shapes, outlet, hex, thread, 1.0)?;
    let large = nozzle(&mut stage.shapes, outlet, hex, thread, FACTOR)?;
    let beside = shifted(&mut stage.shapes, &large, Vec3::new(-26.0, 0.0, 0.0))?;
    stage.show("Smooth nozzle, eight times as large", Look::Brass, beside)?;

    stage.step("The triangles", "The mesh of the nozzle: closed, within 0.002 mm, with one hole right through it.");
    check(stage, &small, 1)?;
    show(stage, &small, FACTOR, Vec3::new(26.0, 0.0, 0.0))?;

    stage.step("Look inside", "A copy cut open along the axis shows bore, funnel and outlet.");
    let front = block(&mut stage.shapes, Vec3::new(-16.0, -16.0, -4.0), Vec3::new(16.0, 0.0, 30.0))?;
    let half = cut(&stage.shapes, &large, &[&front])?;
    let half = shifted(&mut stage.shapes, &half, Vec3::new(0.0, -6.0, 0.0))?;
    stage.show("Nozzle cut open", Look::Copper, half)
}
