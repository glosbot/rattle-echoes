// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Lamp shades that are a part of a ball, made longer at the rim: on around the ball, or straight down as a cone.

use super::longer;
use crate::draw::{arc, at, block, border, level, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Vec3, join, measure, moved,
    solid::{End, Revolve, cone, revolve, sphere},
    surface::{Beyond, Cutter, Keep, trim},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pendant_lamps",
    name: "Three pendant lamps",
    about: "The shade of the left lamp is a small cap of a ball. The other two begin with the same cap and make its rim \
            longer. In the middle the surface goes on in its own shape, so the shade closes like a globe. On the right it \
            goes straight on, so the shade flares out like a bell.",
    look_at: "Blue is the cap that was there, red is what was added. Both red bands are equally wide, measured along the \
              surface. Make the added length larger and the globe closes further while the bell grows wider.",
    variants: &["in its own shape, or straight on"],
    settings: &[
        Setting::length("length", "Length that is added", 45.0, 20.0, 50.0),
        Setting::length("ball", "Radius of the ball", 55.0, 45.0, 65.0),
        Setting::angle("cap", "How deep the first cap is", 52.0, 40.0, 60.0),
    ],
    build,
};

/// The angle of the hole for the socket, seen from the middle of the ball.
const NECK: f64 = 10.0 * PI / 180.0;
/// From one lamp to the next, and how high the ceiling beam lies above the middle of the ball.
const APART: f64 = 160.0;
const BEAM: f64 = 125.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, radius, cap) = (values.number("length")?, values.number("ball")?, values.angle("cap")?);
    let rim = radius * cap.cos();

    stage.step("Cap", format!("An arc of radius {radius} mm turned around the lamp's axis: a shallow cap of a ball."));
    let sheet = dome(stage, radius, cap)?;
    let first = placed(stage, &sheet, -APART)?;
    stage.before("First cap", first)?;
    let flat = TAU * radius * radius * (NECK.cos() - cap.cos());

    stage.step(
        "Longer",
        format!("The rim goes on by {length} mm. Once in the shape of the ball, and once straight on as a cone."),
    );
    let at_rim = |p: Vec3| (p.z - rim).abs() < 1e-6;
    let globe = longer(stage, &sheet, at_rim, length, Beyond::Surface)?;
    let bell = longer(stage, &sheet, at_rim, length, Beyond::Straight)?;
    let around = TAU * radius * radius * (NECK.cos() - (cap + length / radius).cos());
    let (inner, outer) = (radius * cap.sin(), radius * cap.sin() + length * cap.cos());
    let straight = flat + PI * (inner + outer) * length;
    let area = measure(&stage.shapes, &globe)?.area;
    stage.proof("Area, on in its own shape", area, "mm²", around);
    let area = measure(&stage.shapes, &bell)?.area;
    stage.proof("Area, straight on", area, "mm²", straight);

    stage.step(
        "Old and new",
        "The part below the old rim is cut off as its own surface, so that it can have its own colour.",
    );
    let below = level(rim);
    let names = ["Cap as it was", "Globe shade", "Bell shade"];
    for (number, (name, larger)) in names.into_iter().zip([None, Some(&globe), Some(&bell)]).enumerate() {
        let x = (number as f64 - 1.0) * APART;
        let kept = placed(stage, &sheet, x)?;
        stage.show(name, Look::Blue, kept)?;
        if let Some(larger) = larger {
            let added = trim(&mut stage.shapes, larger, &[Cutter::Plane(&below)], &Keep::Back)?;
            let added = placed(stage, &added, x)?;
            stage.show(format!("{name}, added rim"), Look::Red, added)?;
        }
    }

    stage.step("Hang them up", "A socket, a bulb and a cord for each lamp, under one wooden beam.");
    hang(stage, radius)
}

/// The cap of a ball around the origin, open downwards, with a hole at the top for the socket.
fn dome(stage: &mut Stage, radius: f64, cap: f64) -> Result<Body> {
    let outline = border([arc(at(0.0, 0.0), radius, FRAC_PI_2 - cap, FRAC_PI_2 - NECK)]);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place, borders: &[outline], axis, start: 0.0, end: TAU, solid: false };
    revolve(&mut stage.shapes, &step)
}

fn placed(stage: &mut Stage, body: &Body, x: f64) -> Result<Body> {
    let aside = Matrix { origin: Vec3::X * x, ..Matrix::IDENTITY };
    moved(&mut stage.shapes, body, &aside)
}

/// What holds the three shades. All of it stays clear of them.
fn hang(stage: &mut Stage, radius: f64) -> Result<()> {
    let high = |z: f64| Vec3::Z * z;
    let foot = radius * NECK.cos() + 0.1;
    let wide = radius * NECK.sin() + 1.5;
    let socket = cone(
        &mut stage.shapes,
        End { centre: high(foot), radius: wide },
        End { centre: high(foot + 20.0), radius: wide * 0.6 },
    )?;
    let glass = sphere(&mut stage.shapes, high(foot - 24.0), 13.0)?;
    let neck = rod(&mut stage.shapes, high(foot - 16.0), high(foot - 0.1), 6.0)?;
    let bulb = join(&stage.shapes, &[&glass, &neck])?;
    let cord = rod(&mut stage.shapes, high(foot + 20.1), high(BEAM - 0.1), 1.6)?;
    let mut all = [Vec::new(), Vec::new(), Vec::new()];
    for number in [-1.0, 0.0, 1.0] {
        for (list, body) in all.iter_mut().zip([&socket, &bulb, &cord]) {
            list.push(placed(stage, body, number * APART)?);
        }
    }
    let [sockets, bulbs, cords] = all;
    stage.show("Sockets", Look::Brass, together(&sockets)?)?;
    stage.show("Bulbs", Look::White, together(&bulbs)?)?;
    stage.show("Cords", Look::Black, together(&cords)?)?;
    let half = APART + 40.0;
    let beam = block(&mut stage.shapes, Vec3::new(-half, -14.0, BEAM), Vec3::new(half, 14.0, BEAM + 15.0))?;
    stage.show("Ceiling beam", Look::Wood, beam)
}
