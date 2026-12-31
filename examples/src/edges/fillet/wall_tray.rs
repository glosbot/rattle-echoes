// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tray for keys on the wall, half an ellipse in plan: three edges meet in each of its corners, one of them a curve.

use super::{round, same};
use crate::draw::{at, border, level, line, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, measure, moved,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "wall_tray",
    name: "Key tray for the wall",
    about: "A small shelf in the shape of half an ellipse, with a hollow for keys and coins. Everything that a hand \
            touches is round: all edges outside, and inside the floor and the upright corners, so that a coin slides out. \
            Three edges meet in every corner, and one of them is part of an ellipse.",
    look_at: "Look at the four corners outside and at the two in the hollow: the roundings of three edges meet there and \
              go on into each other. The grey tray behind shows the sharp shape.",
    variants: &["edges that branch"],
    settings: &[
        Setting::length("outer", "Radius of the outer edges", 4.0, 2.0, 5.0),
        Setting::length("floor", "Radius in the hollow", 8.0, 3.0, 10.0),
        Setting::length("height", "Height of the tray", 30.0, 26.0, 40.0),
    ],
    build,
};

/// Half the length and the depth of the tray, its wall and its floor.
const LONG: f64 = 70.0;
const DEEP: f64 = 55.0;
const WALL: f64 = 9.0;
const FLOOR: f64 = 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (outer, floor, high) = (values.number("outer")?, values.number("floor")?, values.number("height")?);

    stage.step("Blank", format!("Half an ellipse of 140 x 55 mm, {high} mm high."));
    let blank = half(&mut stage.shapes, 0.0, LONG, DEEP, 0.0, high)?;
    let sharp = hollowed(&mut stage.shapes, &blank, high)?;
    stage.before("Tray with sharp edges", sharp.clone())?;

    stage.step("All outer edges", format!("{outer} mm at the foot, at the top and at the two upright corners."));
    let body = round(&mut stage.shapes, &blank, &[(&|_| true, outer)])?;

    stage.step("Hollow", format!("The same shape, {WALL} mm smaller, down to a floor of {FLOOR} mm."));
    let body = hollowed(&mut stage.shapes, &body, high)?;

    stage.step("Round the hollow", format!("{floor} mm along the floor and in the two upright corners."));
    let inside = |p: Vec3| {
        let upright = same(p.y, WALL) && same(p.x.abs(), LONG - WALL) && p.z < high - 0.1;
        same(p.z, FLOOR) || upright
    };
    let body = round(&mut stage.shapes, &body, &[(&inside, floor)])?;

    stage.step("Screw holes", "Two holes through the back wall to hang it up.");
    let shapes = &mut stage.shapes;
    let mut screws = Vec::new();
    for x in [-32.0, 32.0] {
        let z = high - 8.0;
        screws.push(rod(shapes, Vec3::new(x, -1.0, z), Vec3::new(x, WALL + 1.0, z), 2.75)?);
    }
    let body = cut(shapes, &body, &screws.iter().collect::<Vec<_>>())?;
    let grams = measure(shapes, &body)?.volume * 1.24e-3;
    stage.note("Weight in a plastic of 1.24 g/cm³", grams, "");
    stage.show("Key tray", Look::Wood, body)?;

    stage.step("Sharp one behind it", "The same tray without any rounding, to compare.");
    let away = Matrix { origin: Vec3::new(0.0, 80.0, 0.0), ..Matrix::IDENTITY };
    let twin = moved(&mut stage.shapes, &sharp, &away)?;
    stage.show("Tray with sharp edges, behind it", Look::Grey, twin)
}

/// The blank less the hollow, which is open at the top.
fn hollowed(shapes: &mut Shapes, blank: &Body, high: f64) -> Result<Body> {
    let hollow = half(shapes, WALL, LONG - WALL, DEEP - 2.0 * WALL, FLOOR, high + 5.0)?;
    cut(shapes, blank, &[&hollow])
}

/// Half an elliptical prism whose straight side lies at this `y`.
fn half(shapes: &mut Shapes, y: f64, long: f64, deep: f64, low: f64, high: f64) -> Result<Body> {
    let frame = Frame { origin: at(0.0, y), ..Frame::WORLD };
    let curve = Segment { curve: Curve::Ellipse { frame, major: long, minor: deep }, start: 0.0, end: PI };
    let outline = border([line(at(-long, y), at(long, y))?, curve]);
    raise(shapes, &level(low), &[outline], high - low)
}
