// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A stand for a small phone: a side view of straight lines only, with its corners rounded.

use super::{Corner, arcs_of, on_face, only_area, round};
use crate::draw::{at, block, polygon, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    sketch::{Drawing, shapes::outline},
};

pub(super) const EXAMPLE: Example = Example {
    key: "phone_stand",
    name: "Phone stand with soft edges",
    about: "A stand for a small phone on a desk. Its side view was drawn with straight lines only, and every corner was \
            then rounded in the sketch: small ones where a finger touches, a large one behind the phone to make the bend \
            strong.",
    look_at: "The orange lines show the sharp corners that were cut off, the yellow arcs what took their place. Make \
              the bend behind the phone larger and watch the yellow arc fill it.",
    variants: &["line and line"],
    settings: &[
        Setting::length("round", "Radius of the small corners", 3.5, 1.0, 4.0),
        Setting::length("bend", "Radius of the bend behind the phone", 16.0, 4.0, 22.0),
        Setting::length("width", "Width of the stand", 62.0, 45.0, 90.0),
        Setting::switch("phone", "Show the phone in the stand", true),
    ],
    build,
};

/// The side view, counter-clockwise: to the left is the back of the stand, the phone rests on the face that leans.
const SIDE: [(f64, f64); 10] = [
    (0.0, 0.0),
    (0.0, 24.0),
    (-10.0, 24.0),
    (-13.0, 12.0),
    (-32.0, 12.0),
    (-58.5, 85.2),
    (-68.0, 82.0),
    (-44.0, 11.0),
    (-96.0, 11.0),
    (-96.0, 0.0),
];
/// Which of these corners lies behind the phone.
const BEND: usize = 7;
/// Thickness of the lines that show the sketch.
const WIRE: f64 = 0.9;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (small, bend, width) = (values.number("round")?, values.number("bend")?, values.number("width")?);
    // The side view stands upright and is pushed towards the front, so that one looks straight at it.
    let side = |y: f64| Frame::new(Vec3::new(0.0, y, 0.0), -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("a plane"));
    let front = side(width / 2.0)?;

    let places: Vec<Vec3> = SIDE.iter().map(|&(x, y)| at(x, y)).collect();
    let mut raw = Drawing::default();
    let lines = outline(&mut raw, &places, true)?;
    stage.step("Side view", "Ten straight lines: a flat foot, a lip that holds the phone and a leaning back.");
    let sharp_solid = raise(&mut stage.shapes, &front, &[polygon(&places)?], width)?;
    stage.before("Stand with sharp corners", sharp_solid)?;

    let count = places.len();
    let corners: Vec<Corner> = (0..count)
        .map(|k| {
            let radius = if k == BEND { bend } else { small };
            Corner::shared(lines[(k + count - 1) % count], lines[k], places[k], radius)
        })
        .collect();
    stage.step(
        "Round the corners",
        format!(
            "Nine corners get {small} mm, the bend behind the phone {bend} mm; each arc takes the place of a sharp end."
        ),
    );
    let rounded = round(&raw, &corners)?;
    let area = only_area(&rounded.drawing)?;

    stage.step("Stand", format!("The rounded side view pushed to a width of {width} mm."));
    let body = raise(&mut stage.shapes, &front, &area.borders, width)?;
    stage.show("Stand", Look::Blue, body)?;
    // What the radius cuts off at a corner: the area between the two lines and the arc.
    let mut expected = shoelace(&places);
    for (k, corner) in corners.iter().enumerate() {
        let (a, b, c) = (places[(k + count - 1) % count], places[k], places[(k + 1) % count]);
        let (one, two) = (b - a, c - b);
        let turn = one.cross(two).z.atan2(one.dot(two));
        let part = corner.radius * corner.radius * ((turn.abs() / 2.0).tan() - turn.abs() / 2.0);
        // A corner that turns left sticks out and loses material; one that turns right is a hollow and gains it.
        expected -= part * turn.signum();
    }
    stage.proof("Area of the side view", area.size, "mm²", expected);

    let at_front = side(-width / 2.0)?;
    let cut = on_face(&mut stage.shapes, &at_front, 0.05, &rounded.cut_off, WIRE)?;
    stage.mark("Sharp corners cut off", cut)?;
    let arcs = on_face(&mut stage.shapes, &at_front, 0.05, &arcs_of(&rounded)?, WIRE * 1.6)?;
    stage.show("New arcs", Look::Yellow, arcs)?;
    stage.step("Rubber feet", "Two strips below keep the stand from sliding.");
    let y = width / 2.0 - 4.0;
    for (name, x) in [("Front foot", -20.0), ("Back foot", -88.0)] {
        let foot = block(&mut stage.shapes, Vec3::new(x, -y, -1.6), Vec3::new(x + 12.0, y, -0.05))?;
        stage.show(name, Look::Black, foot)?;
    }

    if values.is_on("phone")? {
        stage.step("Phone", "A small phone leans on the back and stands in the groove behind the lip.");
        let (up, out) = (at(-0.3411, 0.9400), at(0.9400, 0.3411));
        let low = at(-32.0, 12.0) + up * 3.6 + out * 1.0;
        let tall = 104.0;
        let slab = [low, low + out * 8.0, low + out * 8.0 + up * tall, low + up * tall];
        let phone = raise(&mut stage.shapes, &side(width / 2.0 - 6.0)?, &[polygon(&slab)?], width - 12.0)?;
        stage.show("Phone", Look::Black, phone)?;
        // The screen: a thin plate on the face that looks to the front.
        let foot = low + out * 8.05;
        let glass = rounded_rectangle(at(-(width / 2.0 - 9.0), 5.0), at(width / 2.0 - 9.0, tall - 5.0), 4.0)?;
        let normal = Vec3::new(out.x, 0.0, out.y);
        let face = Frame::new(Vec3::new(foot.x, 0.0, foot.y), normal, Vec3::Y);
        let face = face.ok_or_else(|| Error::broken("a screen"))?;
        let screen = raise(&mut stage.shapes, &face, &[glass], 0.4)?;
        stage.show("Screen", Look::Aluminium, screen)?;
    }
    stage.note("Radius of the bend", bend, "mm");
    Ok(())
}

fn shoelace(places: &[Vec3]) -> f64 {
    let pairs = places.iter().zip(places.iter().cycle().skip(1));
    pairs.map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f64>() / 2.0
}
