// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A clamping bar whose long edge is rounded so widely that the ball passes over holes, a pin and a stop.

use super::{round, same};
use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Shapes, Vec3, cut, join, measure, moved};

pub(super) const EXAMPLE: Example = Example {
    key: "stop_bar",
    name: "Clamping bar with a soft front",
    about: "The bar of a bench vice stop. The front edge is rounded so widely that a hand lies on it, although two screw \
            holes, a dowel pin and the end stop stand in the way. The ball rolls as if they were not there, and they stay \
            as they were: the holes open into the round face, the pin and the stop grow out of it.",
    look_at: "Compare with the sharp bar behind it. Follow the round face along the bar: it runs over both holes, around \
              the pin and under the face of the stop. Make the radius larger and the holes lie wholly in the round face.",
    variants: &[
        "rounding wide enough to cover a whole face beside it, or a hole in it",
        "the ball runs into another part of the body, over a corner of it or into a narrow hollow",
    ],
    settings: &[
        Setting::length("radius", "Radius of the front edge", 12.0, 8.0, 14.0),
        Setting::length("row", "Holes from the front edge", 7.0, 5.0, 9.0),
        Setting::length("pin", "Diameter of the dowel pin", 8.0, 6.0, 10.0),
        Setting::length("setback", "End stop behind the front face", 4.0, 3.0, 6.0),
    ],
    build,
};

/// Half the length of the bar, its width and height, and where the end stop begins.
const HALF: f64 = 60.0;
const WIDE: f64 = 36.0;
const HIGH: f64 = 22.0;
const STOP: f64 = 42.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, row) = (values.number("radius")?, values.number("row")?);
    let (pin, setback) = (values.number("pin")? / 2.0, values.number("setback")?);

    stage.step("Sharp bar", "A bar 120 x 36 x 22 mm with two holes, a dowel pin near the front and a stop at one end.");
    let shapes = &mut stage.shapes;
    let bar = block(shapes, Vec3::new(-HALF, 0.0, 0.0), Vec3::new(HALF, WIDE, HIGH))?;
    let mut drills = Vec::new();
    for x in [-36.0, 20.0] {
        drills.push(rod(shapes, Vec3::new(x, row, -1.0), Vec3::new(x, row, HIGH + 9.0), 3.5)?);
    }
    let dowel = rod(shapes, Vec3::new(-10.0, row, 5.0), Vec3::new(-10.0, row, HIGH + 12.0), pin)?;
    let stop = block(shapes, Vec3::new(STOP, setback, 5.0), Vec3::new(HALF, WIDE, HIGH + 14.0))?;
    let sharp = built(shapes, &bar, &drills, &dowel, &stop)?;
    stage.before("Bar with a sharp front edge", sharp.clone())?;

    stage.step(
        "Round the front edge",
        format!("One ball of {radius} mm along the whole edge, over the holes, past the pin and into the stop."),
    );
    let front = |p: Vec3| same(p.y, 0.0) && same(p.z, HIGH);
    let body = round(&mut stage.shapes, &sharp, &[(&front, radius)])?;
    // The second way: round the plain bar first, then drill it and put the pin and the stop on.
    let plain = round(&mut stage.shapes, &bar, &[(&front, radius)])?;
    let other = built(&mut stage.shapes, &plain, &drills, &dowel, &stop)?;
    let volume = measure(&stage.shapes, &body)?.volume;
    let second = measure(&stage.shapes, &other)?.volume;
    stage.proof("Volume, the same as rounded before drilling", volume, "mm³", second);
    stage.show("Clamping bar", Look::Blue, body)?;

    stage.step("Sharp one behind it", "The same bar with its sharp edge, to compare.");
    let away = Matrix { origin: Vec3::new(20.0, 70.0, 0.0), ..Matrix::IDENTITY };
    let twin = moved(&mut stage.shapes, &sharp, &away)?;
    stage.show("Bar with a sharp edge, behind it", Look::Grey, twin)
}

/// The bar with its holes, the pin and the end stop.
fn built(shapes: &mut Shapes, bar: &Body, drills: &[Body], pin: &Body, stop: &Body) -> Result<Body> {
    let drilled = cut(shapes, bar, &drills.iter().collect::<Vec<_>>())?;
    join(shapes, &[&drilled, pin, stop])
}
