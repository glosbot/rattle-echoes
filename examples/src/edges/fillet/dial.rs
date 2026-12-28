// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A dial with a pointer: around its rim one edge turns from an outer into an inner one and back again.

use super::{round, same};
use crate::draw::{at, block, level, raise, rectangle, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Matrix, Result, Vec3, cut, join, moved,
    solid::{End, cone},
};

pub(super) const EXAMPLE: Example = Example {
    key: "dial",
    name: "Dial with a pointer",
    about: "The dial of a timer. Its rim rises like a flat cone, and the pointer sticks out of it, level with the lower end \
            of the cone. So the edge around the dial is an outer one nearly everywhere, but along the pointer it is an \
            inner one. One rounding takes both: it removes material on the way and adds some at the pointer.",
    look_at: "Follow the rim to the pointer. There the round edge ends in a flat face, and a hollow one goes on. Change \
              the radius: both change together. The dial without this rounding stands beside it.",
    variants: &[
        "outer edge that goes on as an inner one, both rounded flat",
        "circle: rim of a pin or hole",
        "corner of three with different radii",
    ],
    settings: &[
        Setting::length("edge", "Radius of the edge around the dial", 5.0, 1.0, 6.0),
        Setting::length("grip", "Radius of the upright edges of the grip", 5.0, 2.0, 7.0),
        Setting::length("pointer", "Width of the pointer", 12.0, 8.0, 16.0),
    ],
    build,
};

/// The dial: its radius, the height of its edge, and where its cone ends.
const DIAL: f64 = 32.0;
const EDGE: f64 = 12.0;
const INNER: f64 = 18.0;
const RISE: f64 = 7.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (edge, grip, half) = (values.number("edge")?, values.number("grip")?, values.number("pointer")? / 2.0);

    stage
        .step("Dial and pointer", "A disc, a flat cone on it, and a bar that is as high as the lower end of the cone.");
    let shapes = &mut stage.shapes;
    let disc = rod(shapes, Vec3::ZERO, Vec3::Z * EDGE, DIAL)?;
    let low = End { centre: Vec3::Z * EDGE, radius: DIAL };
    let top = cone(shapes, low, End { centre: Vec3::Z * (EDGE + RISE), radius: INNER })?;
    let bar = rectangle(at(-half, -DIAL - 11.0), at(half, -DIAL + 9.0))?;
    let bar = raise(shapes, &level(0.0), &[bar], EDGE)?;
    let sharp = join(shapes, &[&disc, &top, &bar])?;
    stage.before("Dial with sharp edges", sharp.clone())?;

    stage.step(
        "Around the dial",
        format!("One rounding of {edge} mm all around, at the disc outwards and along the pointer inwards."),
    );
    let around = |p: Vec3| same(p.z, EDGE) && same(p.x.hypot(p.y), DIAL);
    let body = round(&mut stage.shapes, &sharp, &[(&around, edge)])?;

    stage.step("Grip", format!("A bar to turn it, with {grip} mm at its upright edges and 2 mm at its upper rim."));
    let shapes = &mut stage.shapes;
    let knob = block(shapes, Vec3::new(-8.0, -16.0, EDGE), Vec3::new(8.0, 16.0, 42.0))?;
    let upright = |p: Vec3| p.z > EDGE + 1.0 && p.z < 41.0;
    let knob = round(shapes, &knob, &[(&upright, grip), (&|p| same(p.z, 42.0), 2.0)])?;
    let hole = rod(shapes, -Vec3::Z, Vec3::Z * 25.0, 4.0)?;
    let body = join(shapes, &[&body, &knob])?;
    let body = cut(shapes, &body, &[&hole])?;
    let sharp = join(shapes, &[&sharp, &knob])?;
    let sharp = cut(shapes, &sharp, &[&hole])?;
    stage.show("Dial", Look::Blue, body)?;

    stage.step("Sharp one beside it", "The same dial without the rounding around it, to compare.");
    let away = Matrix { origin: Vec3::new(82.0, 20.0, 0.0), ..Matrix::IDENTITY };
    let twin = moved(&mut stage.shapes, &sharp, &away)?;
    stage.show("Dial with sharp edges, beside it", Look::Grey, twin)
}
