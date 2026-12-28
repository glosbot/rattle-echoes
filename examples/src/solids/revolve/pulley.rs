// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An idler pulley cut open: hollow rim, two ball bearings, and every ring of them one turned outline.

use super::{pappus, round, turned};
use crate::draw::{arc, at, border, line, polygon};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Result, Vec3, measure, sketch::Border};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pulley",
    name: "Belt pulley on two ball bearings",
    about: "A loose pulley that leads a belt. The pulley, the two bearing rings with their ball tracks and the spacer are \
            flat outlines drawn left of the axis and turned only part of the way, so that the inside lies open. The \
            hollow rim comes from a second loop inside the pulley's outline.",
    look_at: "Change the cut to see more or less of the inside. The balls stay whole and run in the grooves of both \
              rings. Set the groove deeper and see the outline with its hole follow.",
    variants: &[
        "full turn",
        "part of a turn, one or two sides",
        "outline beside the axis",
        "outline with arcs",
        "outline with a hole",
        "outline on the other side of the axis",
        "outline that touches the axis",
    ],
    settings: &[
        Setting::angle("cut", "Cut away", 110.0, 45.0, 180.0),
        Setting::length("radius", "Radius of the pulley", 62.0, 54.0, 75.0),
        Setting::length("groove", "Depth of the belt groove", 11.0, 6.0, 13.0),
        Setting::count("balls", "Balls in each bearing", 9, 6, 11),
    ],
    build,
};

/// The middle of the camera's side, as an angle around the upright axis. The outlines lie at 180 degrees.
const FRONT: f64 = -66.0;
/// Half the width of the pulley, and the radius of its bore, where the outer rings sit.
const HALF: f64 = 16.0;
const BORE: f64 = 26.0;
/// The height of the two bearings, their half width, the radius on which the balls run and that of a ball.
const BEARINGS: [f64; 2] = [-11.0, 11.0];
const WIDE: f64 = 5.0;
const PITCH: f64 = 18.0;
const BALL: f64 = 3.8;
const TRACK: f64 = 4.0;

/// An outline given by distance from the axis and height, drawn left of the axis and still counter-clockwise.
fn left(corners: &[(f64, f64)]) -> Result<Border> {
    let corners: Vec<Vec3> = corners.iter().rev().map(|&(r, z)| at(-r, z)).collect();
    polygon(&corners)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let cut = values.number("cut")?;
    // The angles count from the plane of the outlines, which lies at 180 degrees.
    let (from, to) = (FRONT + cut / 2.0 - 180.0, FRONT - cut / 2.0 + 180.0);
    let angle = (to - from).to_radians();

    stage.step(
        "Pulley",
        format!("Left of the axis: a V groove, a bore with a shoulder for the bearings, and a second loop that makes the rim hollow. Turned with {cut} degrees left open."),
    );
    let (radius, groove) = (values.number("radius")?, values.number("groove")?);
    let bottom = radius - groove;
    let mut wheel = vec![left(&[
        (BORE, -HALF),
        (radius, -HALF),
        (radius, -11.0),
        (bottom, -3.5),
        (bottom, 3.5),
        (radius, 11.0),
        (radius, HALF),
        (BORE, HALF),
        (BORE, 6.0),
        (BORE - 3.0, 6.0),
        (BORE - 3.0, -6.0),
        (BORE, -6.0),
    ])?];
    let (inner, outer) = (BORE + 6.0, bottom - 6.0);
    let hollow = [at(-outer, -9.0), at(-outer, 9.0), at(-inner, 9.0), at(-inner, -9.0)];
    wheel.push(polygon(&hollow)?);
    let volume = pappus(&wheel[0], angle) - pappus(&wheel[1], angle);
    let body = super::turned_area(&mut stage.shapes, Vec3::ZERO, &wheel, from, to)?;
    stage.proof("Volume of the pulley", measure(&stage.shapes, &body)?.volume, "mm³", volume);
    stage.show("Pulley", Look::Blue, body)?;
    let flat = super::flat(&mut stage.shapes, Vec3::ZERO, &wheel)?;
    stage.tool("Outline of the pulley", flat)?;

    stage.step("Outer rings", "Each a rectangle with a half-round track cut into its inner side.");
    let half = (TRACK * TRACK - 4.0).sqrt();
    let lean = half.atan2(2.0);
    for (number, z) in BEARINGS.into_iter().enumerate() {
        let outline = border([
            line(at(-BORE, z + WIDE), at(-BORE, z - WIDE))?,
            line(at(-BORE, z - WIDE), at(-PITCH - 2.0, z - WIDE))?,
            line(at(-PITCH - 2.0, z - WIDE), at(-PITCH - 2.0, z - half))?,
            arc(at(-PITCH, z), TRACK, PI + lean, PI - lean),
            line(at(-PITCH - 2.0, z + half), at(-PITCH - 2.0, z + WIDE))?,
            line(at(-PITCH - 2.0, z + WIDE), at(-BORE, z + WIDE))?,
        ]);
        ring(stage, format!("Outer ring {}", number + 1), Look::Steel, &outline, from, to)?;
    }

    stage.step(
        "Inner rings and spacer",
        "The same track on the outer side of a smaller ring, and a sleeve that keeps the two apart.",
    );
    for (number, z) in BEARINGS.into_iter().enumerate() {
        let outline = border([
            line(at(-PITCH + 2.0, z - WIDE), at(-10.0, z - WIDE))?,
            line(at(-10.0, z - WIDE), at(-10.0, z + WIDE))?,
            line(at(-10.0, z + WIDE), at(-PITCH + 2.0, z + WIDE))?,
            line(at(-PITCH + 2.0, z + WIDE), at(-PITCH + 2.0, z + half))?,
            arc(at(-PITCH, z), TRACK, lean, -lean),
            line(at(-PITCH + 2.0, z - half), at(-PITCH + 2.0, z - WIDE))?,
        ]);
        ring(stage, format!("Inner ring {}", number + 1), Look::Aluminium, &outline, from, to)?;
    }
    let sleeve = left(&[(10.0, -6.0), (13.5, -6.0), (13.5, 6.0), (10.0, 6.0)])?;
    ring(stage, "Spacer".into(), Look::Brass, &sleeve, from, to)?;

    let balls = values.count("balls")?;
    stage.step(
        "Balls",
        format!("A half disc turned all the way around its own axis is a ball; {balls} of them sit in each track."),
    );
    for (number, z) in BEARINGS.into_iter().enumerate() {
        let mut all = Vec::new();
        for i in 0..balls {
            let turn = TAU * f64::from(i) / f64::from(balls) + FRONT.to_radians();
            let foot = Vec3::new(PITCH * turn.cos(), PITCH * turn.sin(), z);
            let disc = border([arc(at(0.0, 0.0), BALL, -FRAC_PI_2, FRAC_PI_2), line(at(0.0, BALL), at(0.0, -BALL))?]);
            all.push(round(&mut stage.shapes, foot, &disc)?);
        }
        let size = measure(&stage.shapes, &all[0])?.volume;
        stage.proof(format!("Volume of a ball in bearing {}", number + 1), size, "mm³", 4.0 / 3.0 * PI * BALL.powi(3));
        stage.show(format!("Balls {}", number + 1), Look::Red, crate::draw::together(&all)?)?;
    }

    stage.step(
        "Axle",
        "A bolt with a flange and a base plate, each one outline that reaches the axis, turned all the way.",
    );
    let axle = polygon(&[
        at(0.0, -22.0),
        at(17.0, -22.0),
        at(17.0, -18.0),
        at(14.0, -16.0),
        at(10.0, -16.0),
        at(10.0, 22.0),
        at(7.0, 25.0),
        at(0.0, 25.0),
    ])?;
    let body = round(&mut stage.shapes, Vec3::ZERO, &axle)?;
    stage.proof("Volume of the axle", measure(&stage.shapes, &body)?.volume, "mm³", pappus(&axle, TAU));
    stage.show("Axle", Look::Black, body)?;
    let plate = polygon(&[at(0.0, -30.0), at(38.0, -30.0), at(38.0, -25.0), at(35.0, -22.0), at(0.0, -22.0)])?;
    let body = round(&mut stage.shapes, Vec3::ZERO, &plate)?;
    stage.show("Base plate", Look::Grey, body)
}

fn ring(stage: &mut Stage, name: String, look: Look, outline: &Border, from: f64, to: f64) -> Result<()> {
    let body = turned(&mut stage.shapes, Vec3::ZERO, outline, from, to)?;
    let angle = (to - from).to_radians();
    stage.proof(format!("Volume of {name}"), measure(&stage.shapes, &body)?.volume, "mm³", pappus(outline, angle));
    stage.show(name, look, body)
}
