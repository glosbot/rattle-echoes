// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pull plate with a finger notch and a slanted thumb stop: large bevels to grip, small ones around the corners.

use super::bevel;
use crate::draw::{at, block, level, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Frame, Matrix, Result, Vec3, cut, edge::BevelSize, measure, moved};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "latch",
    name: "Latch pull plate",
    about: "The pull of a sliding latch. Its straight edges get a large bevel for the fingers, the round corners a \
            small one, and where the two meet a small flat step closes the gap. A finger notch bites into one edge, and \
            the bevel runs up to its round wall. The thumb stop beside it has a slanted back.",
    look_at: "Look at the flat steps at the four corners, where the large bevel stops and the small one goes on. Then \
              at the notch: the bevel ends in its round wall, and at the thumb stop, where a bevel along the round rim ends in \
              the slanted face.",
    variants: &[
        "different sizes on edges that go on into each other",
        "end at a round wall, along an arc in a slanted face, or in a corner of four or more faces",
        "same distance on both sides, straight edge",
        "circle: rim of a pin or hole",
    ],
    settings: &[
        Setting::length("grip", "Bevel of the straight edges", 3.0, 2.0, 4.0),
        Setting::length("corner", "Bevel of the round corners", 1.0, 1.0, 1.8),
        Setting::length("notch", "Radius of the finger notch", 8.0, 5.0, 10.0),
        Setting::length("stop", "Bevel of the thumb stop", 2.0, 1.0, 3.0),
    ],
    build,
};

/// Length, width and thickness of the plate, and the radius of its corners.
const LONG: f64 = 80.0;
const WIDE: f64 = 34.0;
const THICK: f64 = 8.0;
const ROUND: f64 = 10.0;
/// Radius and countersink of the screw holes.
const HOLE: f64 = 2.5;
const SINK: f64 = 1.2;
/// The thumb stop: radius, height and how far its back leans.
const STOP: f64 = 11.0;
const HIGH: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (grip, corner) = (values.number("grip")?, values.number("corner")?);
    let (notch, stop) = (values.number("notch")?, values.number("stop")?);
    let (x, y) = (LONG / 2.0, WIDE / 2.0);

    stage.step(
        "Plate",
        format!("A plate of {LONG} x {WIDE} x {THICK} mm with round corners, two holes and a finger notch."),
    );
    let shapes = &mut stage.shapes;
    let outline = rounded_rectangle(at(-x, -y), at(x, y), ROUND)?;
    let plate = raise(shapes, &level(0.0), &[outline], THICK)?;
    let bite = rod(shapes, Vec3::new(0.0, -y, -1.0), Vec3::new(0.0, -y, THICK + 1.0), notch)?;
    let mut blank = cut(shapes, &plate, &[&bite])?;
    for side in [-1.0, 1.0] {
        let drill = rod(shapes, Vec3::new(side * 25.0, 2.0, -1.0), Vec3::new(side * 25.0, 2.0, THICK + 1.0), HOLE)?;
        blank = cut(shapes, &blank, &[&drill])?;
    }
    stage.before("Plate with sharp edges", blank.clone())?;

    stage.step(
        "Bevels",
        format!(
            "{grip} mm along the straight edges of the top, {corner} mm around the corners, and {SINK} mm at the \
             screw holes."
        ),
    );
    let top = |p: Vec3| (p.z - THICK).abs() < 0.01;
    let straight = move |p: Vec3| top(p) && ((p.y.abs() - y).abs() < 0.01 || (p.x.abs() - x).abs() < 0.01);
    let arcs = move |p: Vec3| top(p) && p.x.abs() > x - ROUND && p.y.abs() > y - ROUND;
    let mouths = move |p: Vec3| top(p) && (p.x.abs() - 25.0).hypot(p.y - 2.0) < HOLE + 0.1;
    let level_faces = |centre: Vec3| (centre.z - THICK).abs() < 0.01;
    let shapes = &mut stage.shapes;
    let groups = [
        (&straight as &dyn Fn(Vec3) -> bool, BevelSize::Equal(grip)),
        (&arcs, BevelSize::Equal(corner)),
        (&mouths, BevelSize::Equal(SINK)),
    ];
    let done = bevel(shapes, &blank, &level_faces, &groups)?;
    // A straight edge of length L loses a triangle of d²/2 along it. At the notch of radius r the bevel stops at its wall,
    // which at the distance s from the edge lies sqrt(r² - s²) from the middle of the notch.
    let d = grip;
    let root = (notch * notch - d * d).sqrt();
    let wall = d / 2.0 * (d * root + notch * notch * (d / notch).asin()) - (notch.powi(3) - root.powi(3)) / 3.0;
    let lines = (2.0 * (LONG - 2.0 * ROUND) + 2.0 * (WIDE - 2.0 * ROUND)) * d * d / 2.0 - 2.0 * wall;
    let ring = |radius: f64, size: f64, hole: f64| TAU * (radius + hole * size / 3.0) * size * size / 2.0;
    let around = PI * 2.0 * (ROUND - corner / 3.0) * corner * corner / 2.0;
    let expected = lines + around + 2.0 * ring(HOLE, SINK, 1.0);
    let lost = measure(shapes, &blank)?.volume - measure(shapes, &done)?.volume;
    stage.proof("Material that the bevels take", lost, "mm³", expected);
    stage.show("Pull plate", Look::Aluminium, done)?;

    stage.step(
        "Thumb stop",
        format!("A round stop whose back is cut slanted; {stop} mm along the rest of its rim, ending in that slope."),
    );
    let shapes = &mut stage.shapes;
    let disc = rod(shapes, Vec3::ZERO, Vec3::Z * HIGH, STOP)?;
    let lean = Vec3::new(1.0, 0.0, 0.5) * (1.0 / 1.25_f64.sqrt());
    let slope = Frame { origin: Vec3::X * 4.0, x: Vec3::new(lean.z, 0.0, -lean.x), y: Vec3::Y, z: lean };
    let outline = rounded_rectangle(at(-30.0, -20.0), at(30.0, 20.0), 1.0)?;
    let slab = raise(shapes, &slope, &[outline], 30.0)?;
    let knob = cut(shapes, &disc, &[&slab])?;
    let arc = |p: Vec3| (p.z - HIGH).abs() < 0.01 && p.x < -5.0;
    let flat = |centre: Vec3| (centre.z - HIGH).abs() < 0.01;
    let knob = bevel(shapes, &knob, &flat, &[(&arc, BevelSize::Equal(stop))])?;
    let knob = moved(shapes, &knob, &Matrix { origin: Vec3::new(x + 22.0, 0.0, 0.0), ..Matrix::IDENTITY })?;
    stage.show("Thumb stop", Look::Red, knob)?;

    stage.step("Base rail", "The rail on which the plate slides, its long top edges bevelled.");
    let shapes = &mut stage.shapes;
    let rail = block(shapes, Vec3::new(-x - 6.0, -8.0, -8.0), Vec3::new(x + 34.0, 8.0, -0.4))?;
    let edges = |p: Vec3| (p.z + 0.4).abs() < 0.01 && (p.y.abs() - 8.0).abs() < 0.01;
    let rail = bevel(shapes, &rail, &|_| true, &[(&edges, BevelSize::Equal(2.0))])?;
    stage.show("Rail", Look::Grey, rail)
}
