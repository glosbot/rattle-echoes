// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two oval wheels that roll on each other: one turns evenly, the other now fast, now slow.

use crate::draw::{border, dots, line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, join, measure,
    solid::{End, Extrude, cone, extrude},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "oval_wheels",
    name: "Oval rolling wheels",
    about: "Two equal elliptical wheels, each on a pin in one focus of its ellipse. They touch on the line between the \
            pins wherever the first one stands, so it can drive the second one by rolling alone.",
    look_at: "Turn the first wheel: the second one follows, and the orange dot where they touch wanders along the line. \
              A flatter ellipse makes the motion more uneven.",
    variants: &["elliptical cylinder"],
    settings: &[
        Setting::angle("turn", "Turn of the first wheel", 65.0, 0.0, 360.0),
        Setting::factor("oval", "Short radius, in long radii", 0.7, 0.65, 0.9),
        Setting::length("size", "Long radius of a wheel", 60.0, 45.0, 75.0),
        Setting::length("thick", "Thickness of the wheels", 14.0, 8.0, 22.0),
    ],
    build,
};

/// The radius of the pins, and how high the wheels begin.
const PIN: f64 = 6.0;
const LOW: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (a, thick) = (values.number("size")?, values.number("thick")?);
    let b = a * values.number("oval")?;
    let turn = values.angle("turn")?;
    // The distance from the middle to a focus, and from the first pin to the point where the wheels touch.
    let c = (a * a - b * b).sqrt();
    let touch = b * b / a / (1.0 - c / a * turn.cos());
    let top = LOW + thick;
    let spin = |p: Vec3| {
        let (sin, cos) = turn.sin_cos();
        Vec3::new(p.x * cos + p.y * sin, p.y * cos - p.x * sin, p.z)
    };
    // The point of contact, and the direction in which the first wheel is flat there.
    let contact = Vec3::X * touch;
    let spot = Vec3::new(turn.cos(), turn.sin(), 0.0) * touch;
    let normal = Vec3::new((spot.x - c) / (a * a), spot.y / (b * b), 0.0);
    let normal = spin(normal).unit().ok_or_else(|| Error::broken("no normal"))?;
    // The second wheel is the mirror picture of the first in the common tangent, moved off by a hair.
    let mirror = |way: Vec3| way - normal * (2.0 * way.dot(normal));
    let first = spin(Vec3::X * c);
    let second = contact + mirror(first - contact) + normal * 0.15;
    let pins = [Vec3::ZERO, Vec3::X * (2.0 * a)];
    // The direction from each pin to the middle of its wheel.
    let pointing = [spin(Vec3::X), mirror(spin(Vec3::X)) * -1.0];

    stage.step("Base", "An oval plate with two round pins, two long radii apart.");
    let base = oval(&mut stage.shapes, Vec3::X * a, Vec3::X, [2.3 * a, 1.35 * a], 0.0, 6.0)?;
    let mut with = vec![base];
    for pin in pins {
        with.push(rod(&mut stage.shapes, pin, 5.0, top + 6.0, PIN)?);
    }
    let base = join(&stage.shapes, &with.iter().collect::<Vec<_>>())?;
    stage.show("Base with pins", Look::Black, base)?;

    stage.step(
        "Wheels",
        "Two equal ellipses pushed up to wheels, each with a bore in one focus and an oval opening to save weight.",
    );
    let names = [("First wheel", Look::Brass), ("Second wheel", Look::Aluminium)];
    for (number, (name, look)) in names.into_iter().enumerate() {
        let middle = if number == 0 { first } else { second };
        let blank = oval(&mut stage.shapes, middle, pointing[number], [a, b], LOW, top)?;
        let volume = measure(&stage.shapes, &blank)?.volume;
        stage.proof(format!("Volume of the {}", name.to_lowercase()), volume, "mm³", PI * a * b * thick);
        stage.before(format!("{name} without bore and opening"), blank.clone())?;
        // The second pin stands where the mirror puts it, but for the hair by which the wheel was moved off.
        let at = if number == 0 { pins[0] } else { pins[1] };
        let bore = rod(&mut stage.shapes, at, LOW - 1.0, top + 1.0, PIN + 0.3)?;
        let way = pointing[number];
        let room = [0.5 * b, 0.26 * a];
        let opening =
            oval(&mut stage.shapes, middle + way * (0.42 * a), way.cross(Vec3::Z), room, LOW - 1.0, top + 1.0)?;
        let wheel = cut(&stage.shapes, &blank, &[&bore, &opening])?;
        stage.show(name, look, wheel)?;
    }

    stage.step("Handle", "A knob on the first wheel, and on each pin a round cap.");
    let grip = spin(Vec3::new(c, 0.62 * b, 0.0));
    let knob = rod(&mut stage.shapes, grip, top, top + 20.0, 6.0)?;
    let cap = rod(&mut stage.shapes, grip, top + 20.0, top + 24.0, 8.0)?;
    let knob = join(&stage.shapes, &[&knob, &cap])?;
    stage.show("Handle", Look::Red, knob)?;
    let mut caps = Vec::new();
    for pin in pins {
        caps.push(rod(&mut stage.shapes, pin, top + 6.0, top + 9.0, PIN + 4.0)?);
    }
    stage.show("Caps on the pins", Look::Steel, crate::draw::together(&caps)?)?;

    stage.step("Where they touch", "The dot lies on the line from pin to pin, for every turn.");
    let height = Vec3::Z * (top + 2.0);
    let along = line(pins[0] + height + Vec3::X * 11.0, pins[1] + height - Vec3::X * 11.0)?;
    let along = wires(&mut stage.shapes, [&along], 1.0)?;
    stage.mark("Line between the pins", along)?;
    let dot = dots(&mut stage.shapes, &[contact + height], 6.0)?;
    stage.mark("Point of contact", dot)?;
    stage.note("Distance of the contact from the first pin", touch, "mm");
    // The speed of the second wheel to that of the first is the ratio of the two distances from the pins.
    stage.note("Speed of the second wheel, in that of the first", touch / (2.0 * a - touch), "");
    Ok(())
}

/// A round pin that stands on the point, from one height to another.
fn rod(shapes: &mut Shapes, at: Vec3, from: f64, to: f64, radius: f64) -> Result<Body> {
    let ends = [from, to].map(|z| End { centre: Vec3::new(at.x, at.y, z), radius });
    cone(shapes, ends[0], ends[1])
}

/// An elliptical cylinder that stands upright, its long radius along a direction.
fn oval(shapes: &mut Shapes, at: Vec3, along: Vec3, [major, minor]: [f64; 2], from: f64, to: f64) -> Result<Body> {
    let origin = Vec3::new(at.x, at.y, 0.0);
    let place = Frame::new(origin, Vec3::Z, along).ok_or_else(|| Error::argument("an oval needs a direction"))?;
    let edge = Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major, minor }, start: 0.0, end: TAU };
    let borders = [border([edge])];
    extrude(shapes, &Extrude { place, borders: &borders, start: from, end: to, taper: [0.0; 2], solid: true })
}
