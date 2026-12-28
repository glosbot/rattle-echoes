// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A push button: a spring wound as a helix on a cone, with a pitch that changes, holds the cap up.

use super::bare;
use crate::draw::{circle, level, polygon, raise, rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3,
    curve::Helix,
    measure,
    sketch::Border,
    solid::{End, PathCorners, Pipe, PipeSection, Revolve, cone, pipe, revolve},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "push_button",
    name: "Push button with a conical spring",
    about: "A push button cut open. Its spring is a round wire that follows a helix on a cone: it winds upwards and \
            inwards, and the distance between the turns changes on the way. A conical spring can be pressed very flat, \
            because its turns can slide into each other.",
    look_at: "The orange line beside the button is the bare helix. Press the button and watch the turns move together. \
              Change the pitch at the top to make the turns crowd at one end.",
    variants: &["helix on a cone, with a pitch that changes"],
    settings: &[
        Setting::length("press", "How far the button is pressed", 2.0, 0.0, 6.0),
        Setting::count("turns", "Turns of the spring", 4, 3, 5),
        Setting::factor("ratio", "Pitch at the top compared with the bottom", 0.6, 0.5, 1.6),
        Setting {
            key: "wire",
            name: "Thickness of the wire",
            kind: crate::Kind::Number { default: 1.0, low: 0.8, high: 1.2, step: 0.1, unit: "mm" },
        },
        Setting::choice("hand", "Winding", &["Right hand", "Left hand"]),
    ],
    build,
};

/// The radius of the spring at its bottom and at its top, and its height when the button is not pressed.
const WIDE: f64 = 6.5;
const NARROW: f64 = 3.0;
const FREE: f64 = 18.0;
/// The top of the base plate, on which the spring stands.
const FLOOR: f64 = 2.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (press, wire, ratio) = (values.number("press")?, values.number("wire")?, values.number("ratio")?);
    let turns = f64::from(values.count("turns")?);
    let height = FREE - press;
    // The pitch changes evenly from one end to the other, so the height is the mean pitch times the turns.
    let low_pitch = 2.0 * height / (turns * (1.0 + ratio));
    let high_pitch = ratio * low_pitch;

    stage.step(
        "Helix",
        format!(
            "A helix on a cone, {turns} turns, from {} to {} mm radius. Its pitch goes from {low_pitch:.1} to \
             {high_pitch:.1} mm.",
            WIDE, NARROW
        ),
    );
    let start = FLOOR + wire / 2.0;
    let lean = ((NARROW - WIDE) / height).atan();
    let mut helix = Helix::cone(level(start), WIDE, lean, [low_pitch, high_pitch], turns)?;
    if values.choice("hand")? == "Left hand" {
        helix = helix.other_hand();
    }
    let path = helix.segment(1e-5)?;
    // The bare curve beside the button.
    let beside = Frame { origin: Vec3::new(-29.0, 0.0, start), ..Frame::WORLD };
    let shown = bare(&mut stage.shapes, &Helix { frame: beside, ..helix }, 0.45)?;
    stage.mark("Bare helix", shown)?;
    let ghost = cone(
        &mut stage.shapes,
        End { centre: Vec3::Z * start, radius: WIDE },
        End { centre: Vec3::Z * (start + height), radius: NARROW },
    )?;
    stage.tool("Cone on which the helix lies", ghost)?;

    stage.step("Spring", format!("A round wire of {wire} mm follows the helix."));
    let spring = pipe(
        &mut stage.shapes,
        &Pipe {
            path: std::slice::from_ref(&path),
            section: PipeSection::Round,
            size: wire,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        },
    )?;
    let length = length_of(low_pitch, high_pitch, turns, height);
    stage.proof("Length of the wire", path_length(&helix), "mm", length);
    let volume = measure(&stage.shapes, &spring)?.volume;
    stage.proof("Volume of the wire", volume, "mm³", PI / 4.0 * wire * wire * length);
    stage.show("Spring", Look::Steel, spring)?;

    stage.step("Housing", "A base plate, a wall and a lip that holds the button. The front is cut away.");
    let lip = start + FREE + wire / 2.0 + 2.0;
    let shell = [
        rectangle_of(1.75, 0.0, 12.5, FLOOR)?,
        rectangle_of(10.0, FLOOR, 12.5, lip + 1.5)?,
        rectangle_of(7.25, lip, 10.0, lip + 1.5)?,
    ];
    let base = turned(&mut stage.shapes, &shell[0])?;
    stage.show("Base plate", Look::Black, base)?;
    let wall = turned(&mut stage.shapes, &shell[1])?;
    let ring = turned(&mut stage.shapes, &shell[2])?;
    let case = echoes_kernel::join(&stage.shapes, &[&wall, &ring])?;
    stage.show("Housing", Look::Blue, case)?;
    let pin = raise(&mut stage.shapes, &level(0.0), &[circle(Vec3::ZERO, 1.75)], FLOOR + 8.5)?;
    stage.show("Guide pin", Look::Brass, pin)?;

    stage.step("Button", format!("The cap rests on the narrow end of the spring, {press} mm below its highest place."));
    let seat = start + height + wire / 2.0;
    let profile = [
        (0.0, seat - 2.0),
        (1.5, seat - 2.0),
        (1.5, seat),
        (9.0, seat),
        (9.0, seat + 2.0),
        (6.75, seat + 2.0),
        (6.75, seat + 10.0),
        (5.75, seat + 11.0),
        (0.0, seat + 11.0),
    ]
    .map(|(radius, height)| Vec3::new(radius, height, 0.0));
    let cap = turned(&mut stage.shapes, &polygon(&profile)?)?;
    stage.show("Button", Look::Red, cap)?;
    stage.note("Pitch at the bottom", low_pitch, "mm");
    stage.note("Pitch at the top", high_pitch, "mm");
    Ok(())
}

/// The outline of a ring in the upright plane through the axis, from one radius and height to another.
fn rectangle_of(inner: f64, low: f64, outer: f64, high: f64) -> Result<Border> {
    rectangle(Vec3::new(inner, low, 0.0), Vec3::new(outer, high, 0.0))
}

/// The outline turned about the z axis, but for the quarter that faces the viewer.
fn turned(shapes: &mut Shapes, outline: &Border) -> Result<Body> {
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let step = Revolve {
        place: upright,
        borders: std::slice::from_ref(outline),
        axis: Axis { origin: Vec3::ZERO, direction: Vec3::Z },
        start: (-10.0f64).to_radians(),
        end: 220.0f64.to_radians(),
        solid: true,
    };
    revolve(shapes, &step)
}

/// The length that the kernel gives for its helix.
fn path_length(helix: &Helix) -> f64 {
    helix.length(0.0, helix.end())
}

/// The same length added up from small pieces: at each angle the steps outwards, around and up.
fn length_of(low: f64, high: f64, turns: f64, height: f64) -> f64 {
    let whole = TAU * turns;
    let speed = |angle: f64| {
        let z = (low * angle + (high - low) * angle * angle / (2.0 * whole)) / TAU;
        let climb = (low + (high - low) * angle / whole) / TAU;
        let inwards = (WIDE - NARROW) / height;
        let radius = WIDE - inwards * z;
        (radius * radius + climb * climb * (1.0 + inwards * inwards)).sqrt()
    };
    // Simpson's rule
    let pieces = 2000;
    let step = whole / f64::from(pieces);
    let sum: f64 = (0..=pieces)
        .map(|i| {
            let weight = if i == 0 || i == pieces { 1.0 } else { f64::from(2 + 2 * (i % 2)) };
            weight * speed(step * f64::from(i))
        })
        .sum();
    sum * step / 3.0
}
