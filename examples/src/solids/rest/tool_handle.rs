// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The handle of an electric screwdriver with flat places for a label and a button.

use crate::draw::{at, circle, level, raise, rectangle, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, join, measure,
    plastic::{Rest, rest},
    solid::{End, cone, sphere},
};

pub(super) const EXAMPLE: Example = Example {
    key: "tool_handle",
    name: "Screwdriver handle with places for a label and a button",
    about: "A round handle gives nothing flat to glue a label on or to seat a button. One rest step makes a flat \
            rectangle, another a flat round spot. Where the plane lies inside the handle the step cuts, where it lies \
            above it the step fills.",
    look_at: "The label and the button float over their places. Raise or sink the flat with the height and see it \
              grow out of the handle or bite into it.",
    variants: &["flat place on a round body"],
    settings: &[
        Setting::length("height", "Height of the flat over the handle", -2.0, -4.0, 1.5),
        Setting::length("width", "Width of the label place", 20.0, 12.0, 28.0),
        Setting::length("lift", "Height of the label above its place", 16.0, 0.0, 25.0),
    ],
    build,
};

/// The radius of the grip, which runs along x.
const GRIP: f64 = 18.0;
/// From where to where the label place lies, and the middle and radius of the button place.
const LABEL: [f64; 2] = [28.0, 78.0];
const BUTTON: f64 = 98.0;
const SPOT: f64 = 9.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (height, width) = (values.number("height")?, values.number("width")?);
    let lift = values.number("lift")?;

    stage.step("Handle", "A round grip of 36 mm with a domed end and a thicker ring at the front.");
    let shapes = &mut stage.shapes;
    let round = along(shapes, [0.0, 120.0], [GRIP, GRIP])?;
    let dome = sphere(shapes, Vec3::new(120.0, 0.0, 0.0), GRIP)?;
    let neck = along(shapes, [-14.0, 0.0], [12.0, GRIP])?;
    let grip = join(shapes, &[&round, &dome, &neck])?;
    stage.before("Round handle", grip)?;

    stage.step("Label place", format!("A flat rectangle {width} mm wide, {height} mm from the top of the grip."));
    let z = GRIP + height;
    let outline = rectangle(at(LABEL[0], -width / 2.0), at(LABEL[1], width / 2.0))?;
    let flat = rest(&mut stage.shapes, &round, &Rest { place: level(z), borders: &[outline], wall: None })?;
    // Between the plane and the circle of the grip, over the width of the outline: what is below the plane and above the
    // circle is filled, what is above the plane and below the circle is cut.
    let half = width / 2.0;
    let circle_area = half * (GRIP * GRIP - half * half).sqrt() + GRIP * GRIP * (half / GRIP).asin();
    let added = measure(&stage.shapes, &flat)?.volume - measure(&stage.shapes, &round)?.volume;
    stage.proof(
        "Plastic added, or taken away when below zero",
        added,
        "mm³",
        (LABEL[1] - LABEL[0]) * (width * z - circle_area),
    );

    stage.step("Button place", format!("A round flat of {} mm for the switch, at the same height.", 2.0 * SPOT));
    let spot = circle(Vec3::new(BUTTON, 0.0, 0.0), SPOT);
    let flat = rest(&mut stage.shapes, &flat, &Rest { place: level(z), borders: &[spot], wall: None })?;

    stage.step("Ends", "The domed end and the thick ring are joined to the grip after the flat places are made.");
    let grip = join(&stage.shapes, &[&flat, &dome, &neck])?;
    stage.show("Handle", Look::Blue, grip)?;

    stage.step("Label and button", "A thin label with two stripes and a button, lifted off their places.");
    let label = rounded_rectangle(at(LABEL[0] + 1.0, -half + 1.0), at(LABEL[1] - 1.0, half - 1.0), 3.0)?;
    let label = raise(&mut stage.shapes, &level(z + lift), &[label], 0.6)?;
    stage.show("Label", Look::White, label)?;
    for (number, y) in [(1, -half / 3.0), (2, half / 3.0)] {
        let stripe = rectangle(at(LABEL[0] + 6.0, y - 1.0), at(LABEL[1] - 6.0, y + 1.0))?;
        let stripe = raise(&mut stage.shapes, &level(z + lift + 0.6), &[stripe], 0.3)?;
        stage.show(format!("Stripe {number}"), Look::Red, stripe)?;
    }
    let end = |z: f64, radius: f64| End { centre: Vec3::new(BUTTON, 0.0, z), radius };
    let cap = cone(&mut stage.shapes, end(z + lift, SPOT - 1.5), end(z + lift + 5.0, SPOT - 3.0))?;
    stage.show("Button", Look::Red, cap)?;

    stage.step("Bit holder", "A steel sleeve and a hex bit at the front.");
    let shapes = &mut stage.shapes;
    let sleeve = along(shapes, [-40.0, -14.0], [8.0, 8.0])?;
    let bit = along(shapes, [-70.0, -40.0], [2.5, 4.0])?;
    stage.show("Sleeve", Look::Steel, sleeve)?;
    stage.show("Bit", Look::Aluminium, bit)?;
    Ok(())
}

/// A round piece along x.
fn along(shapes: &mut Shapes, x: [f64; 2], radius: [f64; 2]) -> Result<Body> {
    let end = |i: usize| End { centre: Vec3::new(x[i], 0.0, 0.0), radius: radius[i] };
    cone(shapes, end(0), end(1))
}
