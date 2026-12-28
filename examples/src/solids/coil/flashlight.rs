// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The tail of a flashlight: a spring that narrows to the battery, of any of the three wire sections.

use crate::draw::{at, polygon};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, measure, moved,
    solid::{Revolve, revolve},
    spring::{Across, Beside, Coil, CoilSize, Wire, coil, wire},
    turn,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "flashlight",
    name: "Battery spring of a flashlight",
    about: "A conical spring in the tail cap presses the battery against the lamp. The wire can be round, square or \
            triangular, and the same spring can be given by its turns and height, its turns and pitch, or its height \
            and pitch. The flashlight is cut open.",
    look_at: "Change the section of the wire and the taper. Change how the size is given: the spring stays the same, \
              to the last digit.",
    variants: &[
        "spring with round, square or triangular section; by turns and height, turns and pitch, height and pitch; with a taper",
    ],
    settings: &[
        Setting::choice("section", "Section of the wire", &["Round", "Square", "Triangular"]),
        Setting::choice("given", "The size is given by", &["Turns and height", "Turns and pitch", "Height and pitch"]),
        Setting::angle("taper", "Taper of the cone", -16.0, -20.0, 0.0),
        Setting::length("height", "Height of the spring", 10.0, 8.0, 11.0),
        Setting::count("turns", "Turns", 3, 2, 4),
    ],
    build,
};

/// Radius of the widest turn, and the thickness of the wire or the side of its section.
const RADIUS: f64 = 5.5;
const THICK: f64 = 1.2;

/// Turned about the axis of the light, from corners given as radius and place along it.
fn turned(shapes: &mut Shapes, outline: &[(f64, f64)], from: f64, to: f64) -> Result<Body> {
    let corners: Vec<Vec3> = outline.iter().map(|(r, z)| at(*r, *z)).collect();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let borders = [polygon(&corners)?];
    revolve(shapes, &Revolve { place, borders: &borders, axis, start: from, end: to, solid: true })
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let section = values.choice("section")?;
    let given = values.choice("given")?;
    let taper = values.angle("taper")?;
    let height = values.number("height")?;
    let turns = f64::from(values.count("turns")?);
    let pitch = height / turns;
    let lay = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Y }, FRAC_PI_2)?;
    let size = match given {
        "Turns and height" => CoilSize::TurnsHeight { turns, height },
        "Turns and pitch" => CoilSize::TurnsPitch { turns, pitch },
        _ => CoilSize::HeightPitch { height, pitch },
    };
    // A round wire is made across its way, the others stand in a plane through the axis.
    let (kind, across) = match section {
        "Round" => (Wire::Round(THICK), Across::Wire),
        "Square" => (Wire::Square(THICK), Across::Axis),
        _ => (Wire::TipOut(THICK * 1.3), Across::Axis),
    };

    stage.step("Spring", format!("{} wire, {turns} turns on a cone, {}.", section, given.to_lowercase()));
    let borders = [wire(kind, Beside::On)?];
    let step = Coil { axis: Frame::WORLD, borders: &borders, radius: RADIUS, size, taper, across, left: false };
    let body = coil(&mut stage.shapes, &step)?;
    let found = measure(&stage.shapes, &body)?.volume;
    // The way of the middle of the wire, and the area of its section.
    let whole = turns * TAU;
    let (widens, climbs) = (pitch * taper.tan() / TAU, pitch / TAU);
    let volume = match section {
        "Round" => {
            // The length of a helix on a cone, by its integral.
            let flat = widens.hypot(climbs);
            let primitive = |r: f64| (r * r.hypot(flat) + flat * flat * (r / flat).asinh()) / 2.0;
            let length = if widens.abs() < 1e-9 {
                whole * RADIUS.hypot(flat)
            } else {
                (primitive(RADIUS + widens * whole) - primitive(RADIUS)) / widens
            };
            PI * THICK * THICK / 4.0 * length
        }
        "Square" => THICK * THICK * whole * (RADIUS + widens * whole / 2.0),
        _ => {
            // Three equal sides with the tip outwards: the middle of the area lies a sixth of its depth inwards.
            let (side, depth) = (THICK * 1.3, THICK * 1.3 * 0.75_f64.sqrt());
            side * depth / 2.0 * whole * (RADIUS - depth / 6.0 + widens * whole / 2.0)
        }
    };
    stage.proof("Volume of the wire", found, "mm³", volume);
    stage.note("Radius of the narrowest turn", RADIUS + widens * whole, "mm");
    let body = moved(&mut stage.shapes, &body, &lay)?;
    stage.show("Spring", Look::Copper, body)?;

    stage.step("Tail cap and tube", "A cap behind the spring and the tube of the light, the front half cut away.");
    let cap = [(0.0, -THICK / 2.0 - 3.0), (11.5, -THICK / 2.0 - 3.0), (11.5, -THICK / 2.0), (0.0, -THICK / 2.0)];
    let cap = turned(&mut stage.shapes, &cap, 0.0, TAU)?;
    let cap = moved(&mut stage.shapes, &cap, &lay)?;
    stage.show("Tail cap", Look::Black, cap)?;
    let front = height + THICK * 1.3 / 2.0 + 24.0;
    let tube = [
        (8.6, -THICK / 2.0),
        (10.5, -THICK / 2.0),
        (10.5, front),
        (13.0, front + 8.0),
        (13.0, front + 16.0),
        (11.0, front + 16.0),
        (11.0, front + 9.0),
        (8.6, front),
    ];
    let tube = turned(&mut stage.shapes, &tube, 0.0, PI)?;
    let tube = moved(&mut stage.shapes, &tube, &lay)?;
    stage.show("Tube", Look::Blue, tube)?;

    stage.step("Battery and lamp", "The battery rests on the last turn of the spring; its button meets the lamp.");
    let low = height + THICK * 0.6 + 0.1;
    let high = front - 2.0;
    let cell = [(0.0, low), (7.6, low), (7.6, high), (0.0, high)];
    let cell = turned(&mut stage.shapes, &cell, 0.0, TAU)?;
    let cell = moved(&mut stage.shapes, &cell, &lay)?;
    stage.show("Battery", Look::Green, cell)?;
    let button = [(0.0, high), (2.6, high), (2.6, high + 2.0), (0.0, high + 2.0)];
    let button = turned(&mut stage.shapes, &button, 0.0, TAU)?;
    let button = moved(&mut stage.shapes, &button, &lay)?;
    stage.show("Button of the battery", Look::Aluminium, button)?;
    let lamp = [(0.0, high + 2.2), (4.0, high + 4.0), (6.0, high + 9.0), (0.0, high + 9.0)];
    let lamp = turned(&mut stage.shapes, &lamp, 0.0, TAU)?;
    let lamp = moved(&mut stage.shapes, &lamp, &lay)?;
    stage.show("Lamp", Look::Yellow, lamp)?;
    let glass = [(0.0, front + 12.0), (10.9, front + 12.0), (10.9, front + 13.0), (0.0, front + 13.0)];
    let glass = turned(&mut stage.shapes, &glass, 0.0, TAU)?;
    let glass = moved(&mut stage.shapes, &glass, &lay)?;
    stage.show("Glass", Look::Clear, glass)
}
