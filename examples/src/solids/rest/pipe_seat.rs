// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pipe with a flat seat for a sensor, its wall as thick everywhere.

use crate::draw::{circle, level, polygon, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3, cut, join, measure,
    plastic::{Rest, rest},
    solid::{End, cone, cuboid},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pipe_seat",
    name: "Water pipe with a seat for a sensor",
    about: "A temperature sensor needs a flat place to seal against, but the pipe is round and thin. The rest step \
            makes a flat plate over the pipe and joins it with walls of the same thickness, so that the pipe stays \
            equally strong and water reaches up to the sensor.",
    look_at: "The pipe is cut open lengthways: the seat has the same thickness as the pipe wall, and the room below \
              it belongs to the bore. Change the wall and the height of the seat.",
    variants: &["flat place on a thin wall, equally thick"],
    settings: &[
        Setting::length("outer", "Diameter of the pipe", 50.0, 40.0, 70.0),
        Setting::length("wall", "Thickness of the wall", 3.0, 2.0, 4.0),
        Setting::length("above", "Height of the seat above the pipe", 7.0, 2.0, 10.0),
        Setting::length("size", "Radius of the seat", 13.0, 11.0, 16.0),
    ],
    build,
};

/// Half the length of the pipe.
const HALF: f64 = 70.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (outer, wall) = (values.number("outer")? / 2.0, values.number("wall")?);
    let (above, size) = (values.number("above")?, values.number("size")?);
    let top = outer + above;

    stage.step("Pipe", format!("A pipe of {} mm with a wall of {wall} mm.", 2.0 * outer));
    let shapes = &mut stage.shapes;
    let bar = tube(shapes, [-HALF, HALF], outer)?;
    let bore = tube(shapes, [-HALF - 1.0, HALF + 1.0], outer - wall)?;
    let pipe = cut(shapes, &bar, &[&bore])?;
    stage.before("Round pipe", pipe.clone())?;

    stage.step("Seat", format!("A round flat of {} mm radius, {above} mm above the pipe, as thick as the wall.", size));
    let borders = [circle(Vec3::ZERO, size)];
    let seat = Rest { place: level(top), borders: &borders, wall: Some(wall) };
    let seated = rest(&mut stage.shapes, &pipe, &seat)?;
    let outline = crate::draw::raise(&mut stage.shapes, &level(top), &borders, 0.3)?;
    stage.tool("Outline of the seat", outline)?;

    stage.step("Bore for the sensor", "A hole of 8 mm through the flat plate.");
    let hole = bolt(&mut stage.shapes, [top - wall - 1.0, top + 1.0], 4.0)?;
    let seated = cut(&stage.shapes, &seated, &[&hole])?;

    stage.step("Flanges", "A ring with six holes at each end.");
    let mut flanges = Vec::new();
    for x in [-HALF - 8.0, HALF] {
        let mut borders = vec![circle(Vec3::ZERO, outer + 14.0), round_hole(Vec3::ZERO, outer - wall)];
        for number in 0..6 {
            let angle = TAU * f64::from(number) / 6.0;
            let centre = Vec3::new(angle.cos(), angle.sin(), 0.0) * (outer + 7.5);
            borders.push(round_hole(centre, 3.0));
        }
        let place = Frame { origin: Vec3::new(x, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        flanges.push(crate::draw::raise(&mut stage.shapes, &place, &borders, 8.0)?);
    }
    let whole = join(&stage.shapes, &[&seated, &flanges[0], &flanges[1]])?;

    stage.step("Cut open", "The front half is taken away, so that the inside can be seen.");
    let front = cuboid(
        &mut stage.shapes,
        &Frame { origin: Vec3::new(0.0, -100.0, 0.0), ..Frame::WORLD },
        Vec3::new(300.0, 200.0, 200.0),
    )?;
    let half = cut(&stage.shapes, &whole, &[&front])?;
    let (all, part) = (measure(&stage.shapes, &whole)?.volume, measure(&stage.shapes, &half)?.volume);
    // Pipe, seat and flanges are the same on both sides of the plane.
    stage.proof("Metal in the half", part, "mm³", all / 2.0);
    let straight = PI * (outer * outer - (outer - wall) * (outer - wall)) * 2.0 * HALF;
    stage.note("Metal of the round pipe before", straight, "mm³");
    stage.show("Pipe, cut open", Look::Copper, half)?;

    stage.step("Sensor", "A brass sensor with a hexagon to turn it, lifted above its seat.");
    sensor(stage, top + 22.0)?;
    Ok(())
}

fn tube(shapes: &mut Shapes, x: [f64; 2], radius: f64) -> Result<Body> {
    let end = |x: f64| End { centre: Vec3::new(x, 0.0, 0.0), radius };
    cone(shapes, end(x[0]), end(x[1]))
}

fn bolt(shapes: &mut Shapes, z: [f64; 2], radius: f64) -> Result<Body> {
    let end = |z: f64| End { centre: Vec3::new(0.0, 0.0, z), radius };
    cone(shapes, end(z[0]), end(z[1]))
}

/// The sensor with its lower end at this height.
fn sensor(stage: &mut Stage, z: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    let tip = bolt(shapes, [z, z + 14.0], 3.8)?;
    let corners: Vec<Vec3> = (0..6)
        .map(|i| {
            let angle = TAU * f64::from(i) / 6.0;
            Vec3::new(angle.cos(), angle.sin(), 0.0) * 9.5
        })
        .collect();
    let hex = crate::draw::raise(shapes, &level(z + 14.0), &[polygon(&corners)?], 8.0)?;
    let plug = bolt(shapes, [z + 22.0, z + 34.0], 6.0)?;
    let body = join(shapes, &[&tip, &hex, &plug])?;
    stage.show("Sensor", Look::Brass, body)?;
    let cable = bolt(&mut stage.shapes, [z + 34.0, z + 52.0], 2.2)?;
    stage.show("Cable", Look::Black, cable)?;
    Ok(())
}
