// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A motor shaft with a flat seat, so that the screw of a pulley cannot slip.

use crate::draw::{at, level, rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3, cut, join, measure,
    plastic::{Rest, rest},
    solid::{End, cone, cuboid},
};

pub(super) const EXAMPLE: Example = Example {
    key: "pulley_shaft",
    name: "Motor shaft with a seat for a set screw",
    about: "A small motor drives a belt pulley. A round shaft would let the pulley slip, so a flat seat is cut into it. \
            The screw in the pulley presses on the flat and cannot turn around the shaft.",
    look_at: "The pulley is cut open: the screw stands on the flat place. Switch on the shaft before the operation, \
              and change the depth of the flat.",
    variants: &["flat place on a round body"],
    settings: &[
        Setting::length("diameter", "Diameter of the shaft", 16.0, 12.0, 20.0),
        Setting::length("depth", "Depth of the flat", 2.0, 0.5, 3.0),
        Setting::length("long", "Length of the flat", 30.0, 22.0, 36.0),
    ],
    build,
};

/// The shaft runs along x from the motor, this long.
const SHAFT: f64 = 66.0;
/// The middle of the pulley on the shaft, and half its width.
const PULLEY: f64 = 46.0;
const HALF: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, depth) = (values.number("diameter")? / 2.0, values.number("depth")?);
    let long = values.number("long")?;

    stage.step("Motor", "A round motor with a flange and four screws.");
    motor(stage)?;

    stage.step("Shaft", format!("A round steel shaft of {} mm.", 2.0 * radius));
    let round = tube(&mut stage.shapes, [0.0, SHAFT], radius)?;
    stage.before("Round shaft", round.clone())?;
    let before = measure(&stage.shapes, &round)?.volume;

    stage.step(
        "Flat seat",
        format!("The rest cuts off {depth} mm on top over a length of {long} mm, so that the screw finds a flat."),
    );
    let height = radius - depth;
    // As wide as the flat will be. A wider outline would also fill the shaft up to the plane beside it.
    let half = (radius * radius - height * height).sqrt();
    let outline = rectangle(at(PULLEY - long / 2.0, -half), at(PULLEY + long / 2.0, half))?;
    let seat = Rest { place: level(height), borders: &[outline], wall: None };
    let shaft = rest(&mut stage.shapes, &round, &seat)?;
    // The piece above a chord of a circle, times its length.
    let segment = radius * radius * (height / radius).acos() - height * (2.0 * radius * depth - depth * depth).sqrt();
    let removed = before - measure(&stage.shapes, &shaft)?.volume;
    stage.proof("Steel cut off", removed, "mm³", segment * long);
    stage.note("Width of the flat", 2.0 * half, "mm");
    let mark = rectangle(at(PULLEY - long / 2.0, -half), at(PULLEY + long / 2.0, half))?;
    let mark = crate::draw::raise(&mut stage.shapes, &level(height), &[mark], 0.3)?;
    stage.tool("Outline of the flat", mark)?;
    stage.show("Shaft", Look::Steel, shaft)?;

    stage.step("Pulley", "A belt pulley with a groove, cut open to show the bore and the screw hole.");
    pulley(stage, radius)?;

    stage.step("Set screw", "A short screw without a head. Its end stands flat on the seat.");
    let screw = |shapes: &mut Shapes| -> Result<Body> {
        let end = |z: f64, radius: f64| End { centre: Vec3::new(PULLEY, 0.0, z), radius };
        let body = cone(shapes, end(height, 3.2), end(21.0, 3.2))?;
        let socket =
            cuboid(shapes, &Frame { origin: Vec3::new(PULLEY, 0.0, 21.0), ..Frame::WORLD }, Vec3::new(2.8, 2.8, 6.0))?;
        cut(shapes, &body, &[&socket])
    };
    let screw = screw(&mut stage.shapes)?;
    stage.show("Set screw", Look::Brass, screw)?;
    Ok(())
}

/// A round bar along the shaft from one place to another.
fn tube(shapes: &mut Shapes, along: [f64; 2], radius: f64) -> Result<Body> {
    let end = |x: f64| End { centre: Vec3::new(x, 0.0, 0.0), radius };
    cone(shapes, end(along[0]), end(along[1]))
}

fn motor(stage: &mut Stage) -> Result<()> {
    let shapes = &mut stage.shapes;
    let can = tube(shapes, [-50.0, -7.0], 27.0)?;
    let flange = tube(shapes, [-7.0, -2.0], 31.0)?;
    let collar = tube(shapes, [-2.0, 0.0], 12.0)?;
    let nose = tube(shapes, [-58.0, -50.0], 10.0)?;
    let can = join(shapes, &[&can, &nose])?;
    stage.show("Motor can", Look::Black, can)?;
    let shapes = &mut stage.shapes;
    let plate = join(shapes, &[&flange, &collar])?;
    stage.show("Motor flange", Look::Aluminium, plate)?;
    Ok(())
}

/// The pulley with a V-shaped groove, its front half taken away.
fn pulley(stage: &mut Stage, radius: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    let end = |x: f64, radius: f64| End { centre: Vec3::new(x, 0.0, 0.0), radius };
    let left = tube(shapes, [PULLEY - HALF, PULLEY - 5.0], 23.0)?;
    let slope = cone(shapes, end(PULLEY - 5.0, 23.0), end(PULLEY, 17.0))?;
    let rise = cone(shapes, end(PULLEY, 17.0), end(PULLEY + 5.0, 23.0))?;
    let right = tube(shapes, [PULLEY + 5.0, PULLEY + HALF], 23.0)?;
    let wheel = join(shapes, &[&left, &slope, &rise, &right])?;
    let bore = tube(shapes, [PULLEY - HALF - 1.0, PULLEY + HALF + 1.0], radius)?;
    let top = |z: f64| End { centre: Vec3::new(PULLEY, 0.0, z), radius: 3.5 };
    let hole = cone(shapes, top(0.0), top(30.0))?;
    let front = cuboid(
        shapes,
        &Frame { origin: Vec3::new(PULLEY, -30.0, 0.0), ..Frame::WORLD },
        Vec3::new(3.0 * HALF, 60.0, 60.0),
    )?;
    let wheel = cut(shapes, &wheel, &[&bore, &hole, &front])?;
    stage.note("Volume of the half pulley", measure(&stage.shapes, &wheel)?.volume, "mm³");
    stage.show("Pulley, cut open", Look::Blue, wheel)?;
    Ok(())
}
