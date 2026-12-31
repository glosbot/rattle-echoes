// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tap with a high, bent neck: the bend is a piece of a ring, and so is the room for the water in it.

use crate::draw::{circle, level, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut, intersect, join, measure, moved,
    solid::{End, cone, half_space, sphere, torus_part, torus_slice},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "swan_neck_tap",
    name: "Tap with a swan neck",
    about: "The bend of the pipe is a ring of which only a slice is made, hollowed out by a thinner slice of the same \
            angle. The rosette is a disc with the rim of a ring, and the collar above it a hub with the groove of a ring.",
    look_at: "The neck behind is cut open and filled with water. Bend it further or less: the straight pieces at both \
              ends always go on without a kink.",
    variants: &["a slice of it", "a part of its tube"],
    settings: &[
        Setting::angle("bend", "Angle of the bend", 180.0, 90.0, 215.0),
        Setting::length("reach", "Radius of the bend", 42.0, 34.0, 60.0),
        Setting::length("pipe", "Radius of the pipe", 9.0, 7.0, 12.0),
        Setting::length("height", "Height of the straight pipe", 110.0, 100.0, 150.0),
    ],
    build,
};

/// The wall of the pipe, the length of its straight end, and where the lever sits.
const WALL: f64 = 2.0;
const END: f64 = 28.0;
const VALVE: f64 = 48.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bend, reach) = (values.angle("bend")?, values.number("reach")?);
    let (radius, height) = (values.number("pipe")?, values.number("height")?);

    stage.step(
        "Neck",
        format!("A straight pipe, a slice of a ring over {:.0} degrees, and a straight end.", bend.to_degrees()),
    );
    let outside = neck(&mut stage.shapes, [bend, reach, height], radius)?;
    let inside = neck(&mut stage.shapes, [bend, reach, height], radius - WALL)?;
    let length = height + reach * bend + END;
    let volume = measure(&stage.shapes, &outside)?.volume;
    // A pipe has the volume of a straight one that is as long as its middle line.
    stage.proof("Neck, still solid", volume, "mm³", PI * radius * radius * length);
    stage.before("Neck, still solid", outside.clone())?;
    let tube = cut(&stage.shapes, &outside, &[&inside])?;
    stage.tool("Room for the water", inside.clone())?;

    stage.step("Rosette and collar", "Both lie between the axis and a part of the tube of a ring.");
    let (wide, rim) = (radius + 14.0, 9.0);
    let rosette = torus_part(&mut stage.shapes, &level(0.0), wide, rim, [0.0, FRAC_PI_2], TAU)?;
    let formula = PI * rim * (wide * wide + wide * rim * FRAC_PI_2 + rim * rim * 2.0 / 3.0);
    stage.proof("Rosette", measure(&stage.shapes, &rosette)?.volume, "mm³", formula);
    let collar = torus_part(&mut stage.shapes, &level(rim + 7.0), radius + 10.0, 7.0, [FRAC_PI_2, 1.5 * PI], TAU)?;
    let bore = rod(&mut stage.shapes, Vec3::Z * -1.0, Vec3::Z * 60.0, radius)?;
    let foot = join(&stage.shapes, &[&rosette, &collar])?;
    let foot = cut(&stage.shapes, &foot, &[&bore])?;
    stage.show("Rosette and collar", Look::Brass, foot)?;

    stage.step("Lever", "A ball around the pipe holds the valve, and a slim cone is the lever.");
    let middle = Vec3::Z * VALVE;
    let ball = sphere(&mut stage.shapes, middle, radius + 7.0)?;
    let from = End { centre: middle, radius: 5.0 };
    let tip = middle + Vec3::new(0.0, -(radius + 52.0), 22.0);
    let lever = cone(&mut stage.shapes, from, End { centre: tip, radius: 3.0 })?;
    let knob = sphere(&mut stage.shapes, tip, 6.5)?;
    let through = rod(&mut stage.shapes, Vec3::Z * 20.0, Vec3::Z * 90.0, radius)?;
    let lever = join(&stage.shapes, &[&ball, &lever, &knob])?;
    let lever = cut(&stage.shapes, &lever, &[&through])?;
    stage.show("Neck", Look::Steel, tube.clone())?;
    stage.show("Lever", Look::Brass, lever)?;

    stage.step("Basin", "A plate with a hole for the pipe.");
    let half = Vec3::new(45.0, 45.0, 0.0);
    let plate = crate::draw::block(&mut stage.shapes, -half - Vec3::Z * 12.0, half)?;
    let hole = raise(&mut stage.shapes, &level(-13.0), &[circle(Vec3::ZERO, radius)], 14.0)?;
    let plate = cut(&stage.shapes, &plate, &[&hole])?;
    stage.show("Basin", Look::White, plate)?;

    stage.step("Cut open", "The same neck without its front half, with the water in it.");
    let aside = Matrix { origin: Vec3::X * (2.0 * reach + 95.0), ..Matrix::IDENTITY };
    let plane = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let behind = half_space(&mut stage.shapes, &plane, &[&tube])?;
    let mut halved = |body: &Body| -> Result<Body> {
        let half = intersect(&stage.shapes, body, &behind)?;
        moved(&mut stage.shapes, &half, &aside)
    };
    let (tube, water) = (halved(&tube)?, halved(&inside)?);
    stage.show("Neck, cut open", Look::Steel, tube)?;
    stage.show("Water", Look::Blue, water)
}

/// The solid neck with this radius: its bend, the radius of the bend and the height of the straight pipe.
fn neck(shapes: &mut Shapes, [bend, reach, height]: [f64; 3], radius: f64) -> Result<Body> {
    // The bend begins where the straight pipe ends, on the left of its middle, and rises from there.
    let middle = Vec3::new(reach, 0.0, height);
    let place = Frame { origin: middle, x: -Vec3::X, y: Vec3::Z, z: Vec3::Y };
    let bow = torus_slice(shapes, &place, reach, radius, bend)?;
    let (sin, cos) = bend.sin_cos();
    let from = middle + Vec3::new(-cos, 0.0, sin) * reach;
    let along = Vec3::new(sin, 0.0, cos);
    let straight = rod(shapes, Vec3::ZERO, Vec3::Z * height, radius)?;
    let end = rod(shapes, from, from + along * END, radius)?;
    join(shapes, &[&straight, &bow, &end])
}
