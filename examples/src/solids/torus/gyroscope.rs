// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gyroscope on a stand: a fixed ring, two swinging rings inside it, and a wheel with a heavy rim in the middle.

use crate::draw::together;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    solid::{End, cone, torus},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "gyroscope",
    name: "Gyroscope",
    about: "A wheel that may tumble every way: three rings, one inside the next, hang on pins that cross at right \
            angles. All rings, and the heavy rim of the wheel, are rings of the kernel.",
    look_at: "Swing the first ring and the second one with the two angles. The wheel in the middle goes with them, and \
              no ring touches another.",
    variants: &["whole"],
    settings: &[
        Setting::angle("swing", "Turn of the first ring", 35.0, -90.0, 90.0),
        Setting::angle("nod", "Tilt of the second ring", 35.0, -90.0, 90.0),
        Setting::length("tube", "Thickness of the rings", 8.0, 6.0, 9.0),
        Setting::length("rim", "Thickness of the rim of the wheel", 14.0, 9.0, 17.0),
    ],
    build,
};

/// The radius of the circle of each of the three rings, from outside to inside, and of the rim of the wheel.
const RINGS: [f64; 3] = [82.0, 66.0, 50.0];
const WHEEL: f64 = 31.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let tube = values.number("tube")? / 2.0;
    let rim = values.number("rim")? / 2.0;
    let swing = turn(Vec3::Z, values.angle("swing")?);
    let nod = turn(Vec3::X, values.angle("nod")?);

    stage.step("Rings", "Three rings of the same thickness, each smaller than the one around it.");
    let mut rings = Vec::new();
    for (radius, direction) in RINGS.into_iter().zip([Vec3::Y, Vec3::Y, Vec3::Z]) {
        let ring = torus(&mut stage.shapes, &Axis { origin: Vec3::ZERO, direction }, radius, tube)?;
        let volume = measure(&stage.shapes, &ring)?.volume;
        let name = format!("Volume of the ring of {} mm", 2.0 * radius);
        stage.proof(name, volume, "mm³", 2.0 * PI * PI * radius * tube * tube);
        rings.push(ring);
    }
    let first = moved(&mut stage.shapes, &rings[1], &swing)?;
    let second = moved(&mut stage.shapes, &rings[2], &nod)?;
    let second_seen = moved(&mut stage.shapes, &second, &swing)?;
    stage.show("Outer ring", Look::Brass, rings[0].clone())?;
    stage.show("First swinging ring", Look::Aluminium, first.clone())?;
    stage.show("Second swinging ring", Look::Brass, second_seen)?;

    stage.step("Pins", "Short pins join each ring to the next, cut off at the skin of both rings.");
    // Upright pins between the outer and the first ring.
    let mut upright = Vec::new();
    for side in [-1.0, 1.0] {
        let pin = bar(&mut stage.shapes, Vec3::Z * (side * RINGS[1]), Vec3::Z * (side * RINGS[0]), 3.0)?;
        upright.push(cut(&stage.shapes, &pin, &[&rings[0], &first])?);
    }
    stage.show("Upright pins", Look::Steel, together(&upright)?)?;
    // Level pins between the two swinging rings. They turn with the first ring.
    let mut level = Vec::new();
    for side in [-1.0, 1.0] {
        let pin = bar(&mut stage.shapes, Vec3::X * (side * RINGS[2]), Vec3::X * (side * RINGS[1]), 3.0)?;
        let pin = cut(&stage.shapes, &pin, &[&rings[1], &second])?;
        level.push(moved(&mut stage.shapes, &pin, &swing)?);
    }
    stage.show("Level pins", Look::Steel, together(&level)?)?;

    stage.step("Wheel", "A heavy rim, a thin disc and an axle that rests in the second ring.");
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let heavy = torus(&mut stage.shapes, &axis, WHEEL, rim)?;
    let volume = measure(&stage.shapes, &heavy)?.volume;
    stage.proof("Volume of the rim", volume, "mm³", 2.0 * PI * PI * WHEEL * rim * rim);
    let shapes = &mut stage.shapes;
    let disc = bar(shapes, Vec3::Y * -2.5, Vec3::Y * 2.5, WHEEL)?;
    let hub = bar(shapes, Vec3::Y * -9.0, Vec3::Y * 9.0, 8.0)?;
    let wheel = join(shapes, &[&heavy, &disc, &hub])?;
    let axle = bar(shapes, Vec3::Y * -RINGS[2], Vec3::Y * RINGS[2], 3.0)?;
    let axle = cut(shapes, &axle, &[&rings[2], &wheel])?;
    for (name, look, body) in [("Wheel", Look::Red, wheel), ("Axle", Look::Steel, axle)] {
        let body = moved(&mut stage.shapes, &body, &nod)?;
        let body = moved(&mut stage.shapes, &body, &swing)?;
        stage.show(name, look, body)?;
    }

    stage.step("Stand", "A post under the outer ring on a round foot.");
    let shapes = &mut stage.shapes;
    let bottom = -RINGS[0] - 42.0;
    let foot = bar(shapes, Vec3::Z * (bottom - 10.0), Vec3::Z * bottom, 48.0)?;
    let ends = [(bottom, 14.0), (-RINGS[0], 6.0)].map(|(z, radius)| End { centre: Vec3::Z * z, radius });
    let post = cone(shapes, ends[0], ends[1])?;
    let stand = join(shapes, &[&foot, &post])?;
    let stand = cut(shapes, &stand, &[&rings[0]])?;
    stage.show("Stand", Look::Black, stand)
}

/// A turn around the x axis or the z axis.
fn turn(axis: Vec3, angle: f64) -> Matrix {
    let (sin, cos) = angle.sin_cos();
    if axis == Vec3::X {
        Matrix { x: Vec3::X, y: Vec3::new(0.0, cos, sin), z: Vec3::new(0.0, -sin, cos), origin: Vec3::ZERO }
    } else {
        Matrix { x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z, origin: Vec3::ZERO }
    }
}

/// A round bar between two points.
fn bar(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}
