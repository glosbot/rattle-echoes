// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wall clock: every hour and every minute is a point of one sketch, and the holes and pins stand on these points.

use crate::draw::{at, circle, dots, level, polygon, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3,
    hole::{Depth, Hole, at_points, hole},
    join, measure, moved,
    pattern::{copies, onto_points},
    sketch::Drawing,
    solid::sphere,
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "wall_clock",
    name: "Wall clock with pins",
    about: "A clock without numbers. All its marks are points of one sketch: twelve on the inner circle for the hours, the \
            others farther out for the minutes. A pin goes into the dial on each hour, and a small hole is drilled on \
            each minute between them.",
    look_at: "On the left are the bare points of the sketch, on the right is what stands on them. Move the circle of the \
              hours, and points, holes and pins go along together.",
    variants: &["in the plane"],
    settings: &[
        Setting::length("hours", "Radius of the circle of hours", 80.0, 60.0, 84.0),
        Setting::length("pin", "Diameter of a pin", 6.0, 3.0, 8.0),
        Setting::length("minute", "Diameter of a minute hole", 2.5, 1.0, 4.0),
        Setting {
            key: "time",
            name: "Time",
            kind: crate::Kind::Number { default: 10.15, low: 0.0, high: 12.0, step: 0.05, unit: "h" },
        },
    ],
    build,
};

/// The radius of the clock, that of the circle of minutes, and the thickness of the dial.
const CLOCK: f64 = 110.0;
const MINUTES: f64 = 94.0;
const THICK: f64 = 8.0;
/// The clock hangs upright: x of its sketch runs to the right, y up, and z to the one who looks at it.
const DIAL: Frame = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: Vec3::new(0.0, -1.0, 0.0) };

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, pin, minute) = (values.number("hours")?, values.number("pin")?, values.number("minute")?);

    stage.step("Points", "Sixty points in one sketch: twelve hours on the inner circle, 48 minutes on the outer one.");
    let mut sketch = Drawing::default();
    let (mut hours, mut minutes) = (Vec::new(), Vec::new());
    for number in 0..60 {
        let angle = TAU * f64::from(number) / 60.0;
        let is_hour = number % 5 == 0;
        let place = clockwise(angle) * if is_hour { radius } else { MINUTES };
        let point = sketch.point(place);
        if is_hour { &mut hours } else { &mut minutes }.push(sketch.points[point as usize]);
    }
    // The same points once more, beside the clock.
    let beside = Frame { origin: Vec3::X * -(2.0 * CLOCK + 25.0), ..DIAL };
    let shown = |points: &[Vec3]| points.iter().map(|p| beside.point(*p)).collect::<Vec<_>>();
    let large = dots(&mut stage.shapes, &shown(&hours), 8.0)?;
    let small = dots(&mut stage.shapes, &shown(&minutes), 4.0)?;
    stage.mark("Points of the hours", large)?;
    stage.mark("Points of the minutes", small)?;

    stage.step("Dial", "A disc of 208 mm in a wooden rim of 220 mm.");
    let dial = raise(&mut stage.shapes, &DIAL, &[circle(Vec3::ZERO, CLOCK - 6.0)], THICK)?;
    let rim = [circle(Vec3::ZERO, CLOCK), round_hole(Vec3::ZERO, CLOCK - 6.0)];
    let rim = raise(&mut stage.shapes, &DIAL, &rim, THICK + 14.0)?;
    stage.show("Rim", Look::Wood, rim)?;
    stage.before("Dial without holes", dial.clone())?;

    stage.step(
        "Holes on the points",
        format!("The drill goes to every point: {pin} mm at the hours, {minute} mm at the minutes."),
    );
    let front = Frame { origin: DIAL.point(Vec3::Z * THICK), ..DIAL };
    let whole = measure(&stage.shapes, &dial)?.volume;
    let drilled = drill(&mut stage.shapes, &dial, &at_points(&front, &hours), pin)?;
    let drilled = drill(&mut stage.shapes, &drilled, &at_points(&front, &minutes), minute)?;
    let taken = whole - measure(&stage.shapes, &drilled)?.volume;
    let holes = PI / 4.0 * THICK * (12.0 * pin * pin + 48.0 * minute * minute);
    stage.proof("Volume of all holes", taken, "mm³", holes);
    stage.show("Dial", Look::Blue, drilled)?;

    stage.step("Pins on the points", "The same pin is copied onto the twelve points of the hours. Its head is a ball.");
    let shank = rod(&mut stage.shapes, front.point(Vec3::Z * -THICK), front.point(Vec3::Z * pin), pin / 2.0 - 0.05)?;
    let head = sphere(&mut stage.shapes, front.point(Vec3::Z * pin), pin * 0.8)?;
    let one = join(&stage.shapes, &[&shank, &head])?;
    let places: Vec<Vec3> = hours.iter().map(|p| DIAL.vector(*p)).collect();
    let first = moved(&mut stage.shapes, &one, &Matrix { origin: places[0], ..Matrix::IDENTITY })?;
    let pins = copies(&mut stage.shapes, &first, &onto_points(places[0], &places)?)?;
    stage.show("Pins", Look::Brass, together(&pins)?)?;

    stage.step("Hands", "They stand in front of the dial and turn with the time that you set.");
    let time = values.number("time")?;
    let short = hand(&mut stage.shapes, time / 12.0 * TAU, 48.0, 9.0, 15.0)?;
    let long = hand(&mut stage.shapes, time.fract() * TAU, 78.0, 6.0, 18.5)?;
    let shaft = rod(&mut stage.shapes, DIAL.point(Vec3::Z * THICK), DIAL.point(Vec3::Z * 25.0), 5.0)?;
    let hands = join(&stage.shapes, &[&shaft, &short, &long])?;
    stage.show("Hands", Look::White, hands)
}

/// The direction of a clock hand that has turned by this angle from the top.
fn clockwise(angle: f64) -> Vec3 {
    at(angle.sin(), angle.cos())
}

/// A slim hand, 2.5 mm thick, at a height above the back of the dial.
fn hand(shapes: &mut Shapes, angle: f64, length: f64, width: f64, height: f64) -> Result<Body> {
    let (ahead, right) = (clockwise(angle), clockwise(angle + TAU / 4.0));
    let corner = |along: f64, aside: f64| ahead * along + right * (aside * width / 2.0);
    let outline = [
        corner(-18.0, 0.6),
        corner(length * 0.7, 1.0),
        corner(length, 0.0),
        corner(length * 0.7, -1.0),
        corner(-18.0, -0.6),
    ];
    let place = Frame { origin: DIAL.point(level(height).origin), ..DIAL };
    raise(shapes, &place, &[polygon(&outline)?], 2.5)
}

fn drill(shapes: &mut Shapes, body: &Body, places: &[Axis], diameter: f64) -> Result<Body> {
    let faces = topology(shapes, body)?;
    hole(shapes, body, &faces, places, &Hole::new(diameter, Depth::Through))
}
