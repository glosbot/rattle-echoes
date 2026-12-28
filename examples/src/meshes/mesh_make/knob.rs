// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tiny drawer knob seen through a magnifier: the smooth body and the triangles that the kernel made for it.

use super::facets::{check, show};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, join,
    solid::{End, cone, sphere},
};

pub(super) const EXAMPLE: Example = Example {
    key: "knob",
    name: "Drawer knob under the magnifier",
    about: "A knob of a doll's house drawer, less than a millimetre high. The kernel covers it with triangles that stay \
            within 0.002 mm; here they are made forty times as large, so that one can count them.",
    look_at: "Left the knob as the kernel shows it, built forty times as large. Right the triangles of the tiny knob, \
              enlarged: small triangles where it bends much, long ones where it is straight.",
    variants: &["within 0.002 mm, closed"],
    settings: &[
        Setting::factor("ball", "Radius of the ball of the tiny knob in mm", 0.2, 0.15, 0.3),
        Setting::length("neck", "Length of the neck, enlarged", 6.0, 4.0, 8.0),
        Setting::factor("plate", "Radius of the plate of the tiny knob in mm", 0.2, 0.15, 0.3),
    ],
    build,
};

const FACTOR: f64 = 40.0;

/// The knob, `k` times its real size.
fn knob(shapes: &mut Shapes, radius: f64, neck: f64, plate: f64, k: f64) -> Result<Body> {
    let at = |z: f64| Vec3::Z * (z * k);
    let end = |z: f64, r: f64| End { centre: at(z), radius: r * k };
    let base = cone(shapes, end(0.0, plate), end(0.05, plate * 0.9))?;
    let stem = cone(shapes, end(0.02, 0.09), end(0.05 + neck + 0.1, 0.07))?;
    let ball = sphere(shapes, at(0.05 + neck + 0.8 * radius), radius * k)?;
    join(shapes, &[&base, &stem, &ball])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, neck) = (values.number("ball")?, values.number("neck")? / FACTOR);
    let plate = values.number("plate")?;
    stage.step("Tiny knob", "A plate, a neck and a ball joined into the knob, less than a millimetre high.");
    let small = knob(&mut stage.shapes, radius, neck, plate, 1.0)?;
    let smooth = knob(&mut stage.shapes, radius, neck, plate, FACTOR)?;
    let beside = crate::meshes::mesh_boolean::facet::shifted(&mut stage.shapes, &smooth, Vec3::X * -10.0)?;
    stage.show("Smooth knob, forty times as large", Look::Brass, beside)?;

    stage.step("Its triangles", "The mesh of the tiny knob is closed and stays within 0.002 mm of the true shape.");
    check(stage, &small, 0)?;

    stage.step("Magnified", "Every triangle of the mesh as a flat face, forty times as large.");
    show(stage, &small, FACTOR, Vec3::X * 10.0)
}
