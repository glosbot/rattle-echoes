// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bell crank: a lever with a pivot and two eyes, each arm the convex hull of two round bosses.

use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, cut, join, measure,
    solid::{Hulled, hull},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "bell_crank",
    name: "Bell crank of a linkage",
    about: "A lever that turns a push into a pull at an angle. Each arm is the hull of the pivot boss and the boss of an \
            eye: the sides touch both circles exactly. A second, smaller hull is milled out of each face and leaves a \
            thin web, which saves weight where the arm carries little.",
    look_at: "Change the lengths and the angle of the arms: the sides stay tangent to the bosses. Switch on the two bars \
              to see the hulls before the holes were drilled.",
    variants: &["of round bodies (balls, cylinders), with exact round faces"],
    settings: &[
        Setting::length("first", "Length of the first arm", 72.0, 55.0, 90.0),
        Setting::length("second", "Length of the second arm", 52.0, 45.0, 75.0),
        Setting::angle("angle", "Angle between the arms", 100.0, 70.0, 140.0),
        Setting::length("boss", "Radius of the pivot boss", 15.0, 13.0, 19.0),
    ],
    build,
};

/// Thickness of the arms and of the bosses, the radius of the eyes' bosses and what stays in the middle of an arm.
const ARM: f64 = 8.0;
const HIGH: f64 = 14.0;
const EYE: f64 = 9.0;
const WEB: f64 = 3.0;

/// An upright cylinder about the middle plane.
fn disc(shapes: &mut Shapes, at: Vec3, radius: f64, high: f64) -> Result<Body> {
    let half = Vec3::Z * (high / 2.0);
    rod(shapes, at - half, at + half, radius)
}

/// The hull of two such discs.
fn bar(shapes: &mut Shapes, ends: [(Vec3, f64); 2], high: f64) -> Result<Body> {
    let one = disc(shapes, ends[0].0, ends[0].1, high)?;
    let two = disc(shapes, ends[1].0, ends[1].1, high)?;
    hull(shapes, &[Hulled::Body(&one), Hulled::Body(&two)])
}

/// The area of the hull of two discs of the radii `r` and `s`, `d` apart.
fn area(r: f64, s: f64, d: f64) -> f64 {
    let a = ((r - s) / d).acos();
    r * r * (PI - a) + s * s * a + (r + s) * d * a.sin()
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (first, second) = (values.number("first")?, values.number("second")?);
    let (angle, boss) = (values.number("angle")?.to_radians(), values.number("boss")?);
    let ends = [Vec3::new(first, 0.0, 0.0), Vec3::new(second * angle.cos(), second * angle.sin(), 0.0)];

    stage.step("Arms", "Each arm is the hull of the pivot boss and one eye boss, 8 mm thick.");
    let mut arms = Vec::new();
    for (end, length) in ends.into_iter().zip([first, second]) {
        let body = bar(&mut stage.shapes, [(Vec3::ZERO, boss), (end, EYE)], ARM)?;
        let volume = measure(&stage.shapes, &body)?.volume;
        stage.proof("Volume of an arm's hull", volume, "mm³", ARM * area(boss, EYE, length));
        arms.push(body);
    }
    stage.before("Hull of the first arm", arms[0].clone())?;
    stage.before("Hull of the second arm", arms[1].clone())?;

    stage.step("Bosses", "Round bosses of 14 mm carry the pivot and the eyes.");
    let pivot = disc(&mut stage.shapes, Vec3::ZERO, boss, HIGH)?;
    let mut body = join(&stage.shapes, &[&arms[0], &arms[1], &pivot])?;
    for end in ends {
        let eye = disc(&mut stage.shapes, end, EYE, HIGH)?;
        body = join(&stage.shapes, &[&body, &eye])?;
    }

    stage.step("Pockets", "The hull of two small circles in each face of each arm, down to a web of 3 mm.");
    let deep = (ARM - WEB) / 2.0;
    let mut tools = Vec::new();
    for (end, length) in ends.into_iter().zip([first, second]) {
        let way = end * (1.0 / length);
        for side in [-1.0, 1.0] {
            let level = Vec3::Z * (side * (WEB + deep + 0.5) / 2.0);
            let near = (way * (boss + 5.5) + level, 4.0);
            let far = (way * (length - EYE - 4.5) + level, 3.0);
            tools.push(bar(&mut stage.shapes, [near, far], deep + 0.5)?);
        }
    }
    let tools: Vec<&Body> = tools.iter().collect();
    let body = cut(&stage.shapes, &body, &tools)?;

    stage.step("Bores", "A bore of 12 mm for the pivot and of 8 mm for each eye.");
    let mut holes = vec![disc(&mut stage.shapes, Vec3::ZERO, 6.0, HIGH + 2.0)?];
    for end in ends {
        holes.push(disc(&mut stage.shapes, end, 4.0, HIGH + 2.0)?);
    }
    let holes: Vec<&Body> = holes.iter().collect();
    let body = cut(&stage.shapes, &body, &holes)?;
    stage.note("Mass in aluminium, in grams", measure(&stage.shapes, &body)?.volume * 2.7e-3, "");
    stage.show("Lever", Look::Aluminium, body)?;

    stage.step("Bushes and pins", "Brass bushes in the bores and steel pins that stand out on both sides.");
    let mut places = vec![(Vec3::ZERO, 6.0, "pivot")];
    places.extend(ends.into_iter().zip(["first eye", "second eye"]).map(|(end, name)| (end, 4.0, name)));
    for (at, radius, name) in places {
        let outer = disc(&mut stage.shapes, at, radius - 0.05, HIGH + 1.0)?;
        let inner = disc(&mut stage.shapes, at, radius - 1.5, HIGH + 3.0)?;
        let bush = cut(&stage.shapes, &outer, &[&inner])?;
        stage.show(format!("Bush of the {name}"), Look::Brass, bush)?;
        let pin = disc(&mut stage.shapes, at, radius - 1.55, HIGH + 8.0)?;
        stage.show(format!("Pin of the {name}"), Look::Steel, pin)?;
    }
    Ok(())
}
