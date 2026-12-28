// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An oval stool: seat, cushion and four leaning legs with an oval cross-section, held by oval foot rails.

use crate::draw::{block, border, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, measure,
    solid::{Extrude, extrude},
};
use std::f64::consts::{PI, SQRT_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "stool",
    name: "Oval bar stool",
    about: "A stool in which everything round is oval. Seat and cushion are flat elliptical cylinders. The legs are \
            elliptical cylinders set aslant, cut off level at the floor and under the seat.",
    look_at: "Look at the feet: a slanted oval leg leaves an oval on the floor. Splay the legs and make the stool taller \
              or the seat longer.",
    variants: &["elliptical cylinder"],
    settings: &[
        Setting::length("height", "Height under the seat", 520.0, 420.0, 620.0),
        Setting::angle("splay", "Slant of the legs", 9.0, 0.0, 14.0),
        Setting::length("long", "Length of the seat", 400.0, 340.0, 480.0),
        Setting::length("wide", "Width of the seat", 290.0, 250.0, 340.0),
        Setting::length("rest", "Height of the foot rails", 170.0, 100.0, 250.0),
    ],
    build,
};

/// The long and the short radius of a leg.
const LEG: [f64; 2] = [30.0, 17.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (height, splay) = (values.number("height")?, values.angle("splay")?);
    let (a, b) = (values.number("long")? / 2.0, values.number("wide")? / 2.0);
    let rest = values.number("rest")?;
    let upright = Frame::WORLD;

    stage.step("Seat", "A thick oval board of wood.");
    let seat = oval(&mut stage.shapes, upright, [a, b], height, height + 32.0)?;
    let volume = measure(&stage.shapes, &seat)?.volume;
    stage.proof("Wood in the seat", volume, "mm³", PI * a * b * 32.0);
    stage.show("Seat", Look::Wood, seat)?;

    stage.step("Cushion", "A second oval, a little smaller, and on it a third one that makes its edge soft.");
    let pad = oval(&mut stage.shapes, upright, [a - 14.0, b - 14.0], height + 32.0, height + 60.0)?;
    stage.show("Cushion", Look::Red, pad)?;
    let top = oval(&mut stage.shapes, upright, [a - 34.0, b - 34.0], height + 60.0, height + 70.0)?;
    stage.show("Top of the cushion", Look::Red, top)?;

    stage.step("Legs", "Four oval bars set aslant, longer than needed, then cut off level at both ends.");
    let floor = block(&mut stage.shapes, Vec3::new(-900.0, -900.0, -300.0), Vec3::new(900.0, 900.0, 0.0))?;
    let under = block(&mut stage.shapes, Vec3::new(-900.0, -900.0, height), Vec3::new(900.0, 900.0, 900.0))?;
    let mut legs = Vec::new();
    for (number, (side, front)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
        let joint = Vec3::new(side * 0.56 * a, front * 0.52 * b, height);
        // The foot stands farther out than the joint, along the line from the middle of the seat.
        let out = Vec3::new(side, front, 0.0) * (1.0 / SQRT_2);
        let foot = Vec3::new(joint.x, joint.y, 0.0) + out * (height * splay.tan());
        let way = (joint - foot).unit().ok_or_else(|| Error::argument("a leg without length"))?;
        let flat = out.cross(Vec3::Z);
        let frame = Frame::new(foot, way, flat).ok_or_else(|| Error::argument("a leg needs two directions"))?;
        let long = height / splay.cos();
        let blank = oval(&mut stage.shapes, frame, LEG, -40.0, long + 40.0)?;
        if number == 0 {
            stage.before("A leg before it is cut to length", blank.clone())?;
        }
        let leg = cut(&stage.shapes, &blank, &[&floor, &under])?;
        let volume = measure(&stage.shapes, &leg)?.volume;
        if number == 0 {
            // Cut by two level planes, a slanted oval bar holds the area of its oval times the way along its axis.
            stage.proof("Wood in one leg", volume, "mm³", PI * LEG[0] * LEG[1] * long);
        }
        stage.show(format!("Leg {}", number + 1), Look::Black, leg.clone())?;
        legs.push(leg);
    }

    stage.step("Foot rails", format!("Four oval rails {rest} mm above the floor, cut to fit between the legs."));
    // The middles of the four legs at this height, in their order around the seat.
    let reach = (height - rest) * splay.tan() / SQRT_2;
    let (x, y) = (0.56 * a + reach, 0.52 * b + reach);
    let corners = [Vec3::new(-x, -y, rest), Vec3::new(x, -y, rest), Vec3::new(x, y, rest), Vec3::new(-x, y, rest)];
    let mut rails = Vec::new();
    for (number, (from, to)) in corners.iter().zip(corners.iter().cycle().skip(1)).enumerate() {
        let way = (*to - *from).unit().ok_or_else(|| Error::argument("a rail without length"))?;
        // The long radius of the rail stands upright.
        let frame = Frame::new(*from, way, Vec3::Z).ok_or_else(|| Error::argument("a rail needs two directions"))?;
        let rail = oval(&mut stage.shapes, frame, [15.0, 9.0], 0.0, (*to - *from).length())?;
        // Rails along the sides run from the left legs or the front legs to the others, as the legs are numbered.
        let ends: [usize; 2] = [[0, 1], [1, 3], [3, 2], [2, 0]][number];
        rails.push(cut(&stage.shapes, &rail, &[&legs[ends[0]], &legs[ends[1]]])?);
    }
    stage.show("Foot rails", Look::Brass, together(&rails)?)
}

/// An elliptical cylinder along the z axis of a frame, its long radius along the x axis.
fn oval(shapes: &mut Shapes, place: Frame, [major, minor]: [f64; 2], from: f64, to: f64) -> Result<Body> {
    let edge = Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major, minor }, start: 0.0, end: TAU };
    let borders = [border([edge])];
    extrude(shapes, &Extrude { place, borders: &borders, start: from, end: to, taper: [0.0; 2], solid: true })
}
