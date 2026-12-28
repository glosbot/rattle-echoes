// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A scissor lift: one flat bar is drawn, and every bar of the lift is a copy of it, turned and put in its place.

use crate::draw::{arc, at, block, border, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Frame, Matrix, Result, Shapes, Vec3, join, measure, moved, turn};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "scissor_lift",
    name: "Scissor lift",
    about: "A lifting table stands on crossed bars. One bar is drawn lying flat; all the others are copies of it, \
            turned about the same axis by the same angle, one way or the other, and put into their places. The height \
            of the table follows from that angle alone.",
    look_at: "The pale bar beside the lift is the one that is drawn. Change the angle and the table rises or sinks. \
              Add stages and make the bars longer.",
    variants: &["copy", "by a matrix, around an axis"],
    settings: &[
        Setting::angle("angle", "Angle of the bars", 32.0, 12.0, 58.0),
        Setting::count("stages", "Stages", 3, 1, 4),
        Setting::length("length", "Length of a bar between its pins", 260.0, 220.0, 340.0),
    ],
    build,
};

/// The height of the lowest pins, half the width of a bar and half the distance between the two sides.
const LOW: f64 = 46.0;
const HALF: f64 = 12.0;
const WIDE: f64 = 70.0;

/// A flat bar with round ends, lying along x with its middle at the origin, `thick` behind it.
fn bar(shapes: &mut Shapes, length: f64) -> Result<Body> {
    let end = length / 2.0;
    let outline = border([
        line(at(-end, -HALF), at(end, -HALF))?,
        arc(at(end, 0.0), HALF, -FRAC_PI_2, FRAC_PI_2),
        line(at(end, HALF), at(-end, HALF))?,
        arc(at(-end, 0.0), HALF, FRAC_PI_2, FRAC_PI_2 + PI),
    ]);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    raise(shapes, &place, &[outline], 8.0)
}

fn shift(to: Vec3) -> Matrix {
    Matrix { origin: to, ..Matrix::IDENTITY }
}

fn across(shapes: &mut Shapes, x: f64, z: f64, half: f64, radius: f64) -> Result<Body> {
    rod(shapes, Vec3::new(x, -half, z), Vec3::new(x, half, z), radius)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let angle = values.angle("angle")?;
    let stages = values.count("stages")?;
    let length = values.number("length")?;
    let (step, reach) = (length * angle.sin(), length * angle.cos() / 2.0);

    stage.step("One bar", "A flat bar with round ends, drawn lying flat beside the lift.");
    let drawn = bar(&mut stage.shapes, length)?;
    let beside = moved(&mut stage.shapes, &drawn, &shift(Vec3::new(0.0, -WIDE - 70.0, 8.0)))?;
    stage.show("The bar that is drawn", Look::White, beside)?;

    stage.step(
        "Scissors",
        format!(
            "Copies turned {:.0} degrees up and down, two on each side for each of the {stages} stages.",
            angle.to_degrees()
        ),
    );
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let (mut rising, mut falling) = (Vec::new(), Vec::new());
    let mut top = 0.0;
    for side in [-1.0, 1.0] {
        for number in 0..stages {
            let middle = LOW + step * (f64::from(number) + 0.5);
            // The bar that rises lies outside, the other one just inside of it.
            let outer = Vec3::new(0.0, side * WIDE + 4.0, middle);
            let inner = Vec3::new(0.0, side * (WIDE - 8.5) + 4.0, middle);
            for (list, turned, to) in [(&mut rising, -angle, outer), (&mut falling, angle, inner)] {
                let place = turn(&axis, turned)?.then(&shift(to));
                let copy = moved(&mut stage.shapes, &drawn, &place)?;
                top = measure(&stage.shapes, &copy)?.centre.z.max(top);
                list.push(copy);
            }
        }
    }
    let highest = LOW + step * f64::from(stages);
    // Each stage is as high as a bar times the sine of its angle, and the highest bar is in the middle of the last one.
    stage.proof("Height of the middle of the highest bar", top, "mm", highest - step / 2.0);
    stage.note("Height of the table", highest + 31.1, "mm");
    stage.show("Rising bars", Look::Yellow, together(&rising)?)?;
    stage.show("Falling bars", Look::Blue, together(&falling)?)?;

    stage.step("Pins and rollers", "Pins cross the whole lift at the middle and the ends of the bars.");
    let shapes = &mut stage.shapes;
    let mut pins = Vec::new();
    for number in 0..=stages {
        let z = LOW + step * f64::from(number);
        for x in [-reach, reach] {
            pins.push(across(shapes, x, z, WIDE + 7.0, 6.0)?);
        }
        if number < stages {
            pins.push(across(shapes, 0.0, z + step / 2.0, WIDE + 9.0, 6.0)?);
        }
    }
    let mut rollers = Vec::new();
    for z in [LOW, highest] {
        for side in [-1.0, 1.0] {
            let y = side * (WIDE + 10.0);
            rollers.push(rod(shapes, Vec3::new(reach, y - 5.0, z), Vec3::new(reach, y + 5.0, z), 15.0)?);
        }
    }
    stage.show("Pins", Look::Steel, together(&pins)?)?;
    stage.show("Rollers", Look::Black, together(&rollers)?)?;

    stage.step("Base and table", "A base below the rollers, and a table with its load on the highest pins.");
    base_and_table(stage, reach, highest)?;

    stage.step("Ram", "A barrel and a rod, made upright and turned so that they push the first middle pin.");
    ram(stage, reach, step)
}

fn base_and_table(stage: &mut Stage, reach: f64, highest: f64) -> Result<()> {
    let v = Vec3::new;
    let long = reach.max(110.0) + 45.0;
    let shapes = &mut stage.shapes;
    let plate = block(shapes, v(-long, -WIDE - 30.0, 0.0), v(long, WIDE + 30.0, LOW - 15.0))?;
    let ears = [-1.0, 1.0].map(|side| {
        let y = side * (WIDE + 14.0);
        block(shapes, v(-reach - 12.0, y - 5.0, LOW - 17.0), v(-reach + 12.0, y + 5.0, LOW + 12.0))
    });
    let [near, far] = ears;
    let base = join(shapes, &[&plate, &near?, &far?])?;
    stage.show("Base", Look::Grey, base)?;
    let under = highest + 15.1;
    let table = block(&mut stage.shapes, v(-long, -WIDE - 30.0, under), v(long, WIDE + 30.0, under + 16.0))?;
    stage.show("Table", Look::Steel, table)?;
    let mut boxes = Vec::new();
    for (x, y, size) in [(-60.0, -20.0, 80.0), (40.0, 20.0, 64.0), (105.0, -30.0, 46.0)] {
        let low = v(x - size / 2.0, y - size / 2.0, under + 16.0);
        boxes.push(block(&mut stage.shapes, low, low + v(size, size, size * 0.8))?);
    }
    stage.show("Load", Look::Wood, together(&boxes)?)
}

/// The ram from a foot on the base to the middle pin of the first stage.
fn ram(stage: &mut Stage, reach: f64, step: f64) -> Result<()> {
    let foot = Vec3::new(-reach * 0.7, 0.0, LOW - 8.0);
    let way = Vec3::new(0.0, 0.0, LOW + step / 2.0) - foot;
    let lean = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Y }, way.x.atan2(way.z))?;
    let place = lean.then(&shift(foot));
    let barrel = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * (way.length() * 0.6), 13.0)?;
    let inner = rod(&mut stage.shapes, Vec3::Z * (way.length() * 0.55), Vec3::Z * way.length(), 7.0)?;
    let barrel = moved(&mut stage.shapes, &barrel, &place)?;
    let inner = moved(&mut stage.shapes, &inner, &place)?;
    stage.note("Length of the ram", way.length(), "mm");
    stage.show("Ram barrel", Look::Red, barrel)?;
    stage.show("Ram rod", Look::Brass, inner)
}
