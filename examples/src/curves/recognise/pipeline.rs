// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pipe run of six pieces, each described in its own way: which of them lie on one and the same cylinder?

use super::{COLOURS, groups};
use crate::draw::{arrow, block, circle, raise, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Error, Frame, Result, Vec3, surface::Surface};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "pipeline",
    name: "Pipe run on supports",
    about: "Six pieces of a pipe run come with six descriptions of their walls: each with its own point on the axis, \
            some pointing forwards and some backwards. Pieces whose walls are one cylinder get one colour. One piece sits \
            a little high, one is tilted and one is wider, so each of these is a cylinder of its own.",
    look_at: "The arrows show which way each description points; they do not matter. The colours do: blue pieces are one \
              surface. Set the raise, the tilt or the extra radius to 0 and that piece turns blue. More than 0.000001 mm \
              off counts as different.",
    variants: &["two descriptions of one surface"],
    settings: &[
        Setting::length("shift", "Piece 4 raised by", 4.0, 0.0, 6.0),
        Setting::angle("tilt", "Piece 2 tilted by", 4.0, 0.0, 6.0),
        Setting::length("extra", "Piece 5 wider by", 2.0, 0.0, 3.0),
    ],
    build,
};

/// Radius and wall of the pipe, height of its axis, length of a piece and the step from one to the next.
const RADIUS: f64 = 12.0;
const WALL: f64 = 2.0;
const HEIGHT: f64 = 40.0;
const LENGTH: f64 = 42.0;
const STEP: f64 = 45.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (shift, tilt, extra) = (values.number("shift")?, values.angle("tilt")?, values.number("extra")?);

    stage.step(
        "Six descriptions",
        "Every wall is a cylinder: a point on the axis, the direction of the axis, a radius.",
    );
    // Where on the axis each description starts, far from the piece for some, and which way it points.
    let starts = [-20.0, 300.0, -500.0, 75.0, 0.0, 1000.0];
    let ways = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
    let (mut surfaces, mut ends, mut radii) = (Vec::new(), Vec::new(), Vec::new());
    for number in 0..6 {
        let middle = Vec3::new(STEP * (number as f64 - 2.5), 0.0, HEIGHT + if number == 3 { shift } else { 0.0 });
        let angle = if number == 1 { tilt } else { 0.0 };
        let along = Vec3::new(angle.cos(), 0.0, angle.sin());
        let across = Vec3::new(-angle.sin(), 0.0, angle.cos());
        let radius = if number == 4 { RADIUS + extra } else { RADIUS };
        let origin = middle + along * (starts[number] - middle.x);
        let frame = Frame::new(origin, along * ways[number], across);
        let frame = frame.ok_or_else(|| Error::argument("no axis"))?;
        surfaces.push(Surface::Cylinder { frame, radius });
        ends.push([middle - along * (LENGTH / 2.0), middle + along * (LENGTH / 2.0)]);
        radii.push(radius);
    }

    stage.step("Same or not", "Each description is compared with those before it. The same surface, the same colour.");
    let numbers = groups(&surfaces);

    stage.step("Pipe pieces", "Each piece is drawn round its own axis, in the colour of its group.");
    for (number, ((group, [from, to]), radius)) in numbers.iter().zip(&ends).zip(&radii).enumerate() {
        let way = (*to - *from) * (1.0 / LENGTH);
        let across = Vec3::new(-way.z, 0.0, way.x);
        let place = Frame::new(*from, way, across).ok_or_else(|| Error::argument("no axis"))?;
        let borders = [circle(Vec3::ZERO, *radius), round_hole(Vec3::ZERO, radius - WALL)];
        let piece = raise(&mut stage.shapes, &place, &borders, LENGTH)?;
        stage.show(format!("Piece {}", number + 1), COLOURS[*group], piece)?;
    }

    stage.step("Directions", "Above each piece, an arrow the way its description points.");
    let mut arrows = Vec::new();
    for (number, way) in ways.iter().enumerate() {
        let middle = Vec3::new(STEP * (number as f64 - 2.5), 0.0, HEIGHT + 28.0);
        let half = Vec3::X * (15.0 * way);
        arrows.push(arrow(&mut stage.shapes, middle - half, middle + half, 2.4)?);
    }
    let arrows = together(&arrows)?;
    stage.mark("Directions of the descriptions", arrows)?;

    stage.step("Supports", "A plate and a saddle block under every piece.");
    let ground = block(&mut stage.shapes, Vec3::new(-145.0, -30.0, -6.0), Vec3::new(145.0, 30.0, 0.0))?;
    stage.show("Base plate", Look::Grey, ground)?;
    let mut saddles = Vec::new();
    for number in 0..6 {
        let x = STEP * (f64::from(number) - 2.5);
        let (low, high) = (Vec3::new(x - 5.0, -14.0, 0.1), Vec3::new(x + 5.0, 14.0, HEIGHT - RADIUS - 3.5));
        saddles.push(block(&mut stage.shapes, low, high)?);
    }
    stage.show("Saddles", Look::Steel, together(&saddles)?)?;

    let different = 1 + [shift, tilt, extra].iter().filter(|value| **value > 0.0).count();
    let found = numbers.iter().max().map_or(0, |last| last + 1);
    stage.proof("Different cylinders among the six", found as f64, "", different as f64);
    // How far a piece lies from the first cylinder, at many places of its wall.
    let reference = &surfaces[0];
    let farthest = |number: usize| {
        let Surface::Cylinder { frame, .. } = &surfaces[number] else { return 0.0 };
        let mut most: f64 = 0.0;
        for end in ends[number] {
            let v = (end - frame.origin).dot(frame.z);
            for degree in 0..360 {
                let p = surfaces[number].point(TAU * f64::from(degree) / 360.0, v);
                most = most.max(reference.nearest(p).distance.abs());
            }
        }
        most
    };
    stage.proof("Wall of piece 4 off the first cylinder", farthest(3), "mm", shift);
    let leans = LENGTH / 2.0 * tilt.sin() + RADIUS * (1.0 - tilt.cos());
    stage.proof("Wall of piece 2 off the first cylinder", farthest(1), "mm", leans);
    stage.proof("Wall of piece 5 off the first cylinder", farthest(4), "mm", extra);
    stage.proof("Wall of piece 6, pointing backwards, off the first", farthest(5), "mm", 0.0);
    Ok(())
}
