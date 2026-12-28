// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Buckets that stack into one another: the draft gives the lean, and the rounding at the floor keeps its radius.

use super::{Lean, lean};
use crate::draw::{arc, at, border, level, line, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut,
    edge::{Radius, Rounding, fillet},
    face::{Around, Slant},
    measure, moved,
    solid::{Revolve, cuboid, revolve},
    topology,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "buckets",
    name: "Buckets that stack",
    about: "A round bucket begins as a cylinder whose floor edge is rounded. The draft leans the wall around the rim: \
            the cylinder becomes a cone, and the rounding rolls along it with the same radius. With the inside \
            cut out, the buckets go into one another, which upright walls never could.",
    look_at: "The stack on the right is cut open: the gap between the buckets is what the lean makes. With a smaller \
              angle the buckets sit higher in one another.",
    variants: &["cylinders and cones", "roundings beside a wall that keep their radius"],
    settings: &[
        Setting::angle("angle", "Lean of the wall", 8.0, 5.0, 12.0),
        Setting::length("rounding", "Radius at the floor", 6.0, 3.0, 9.0),
        Setting::length("height", "Height", 50.0, 35.0, 60.0),
    ],
    build,
};

/// Radius of the rim and thickness of the wall.
const RIM: f64 = 30.0;
const WALL: f64 = 1.4;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, round) = (values.angle("angle")?, values.number("rounding")?);
    let height = values.number("height")?;

    stage.step("Cylinder", format!("A bar of {} mm, and its floor edge rounded with {round} mm.", 2.0 * RIM));
    let blank = rounded_bar(&mut stage.shapes, 0.0, height, RIM, round)?;
    stage.before("Upright cylinder", blank.clone())?;

    stage.step(
        "Draft",
        format!("The wall leans by {} degrees around the top face; the rounding stays.", angle.to_degrees().round()),
    );
    let drafted = leaned(stage, &blank, height, angle, round)?;
    let drawn = profile(&mut stage.shapes, height, angle, round)?;
    let drawn = measure(&stage.shapes, &drawn)?.volume;
    stage.proof("Volume of the solid bucket", measure(&stage.shapes, &drafted)?.volume, "mm³", drawn);

    stage.step(
        "Inside",
        format!(
            "A second bar, {WALL} mm smaller all around and with a floor rounding {WALL} mm smaller, gets the same \
             draft and is cut out."
        ),
    );
    // Seen along the floor, a leaning wall of this thickness is a little wider than the thickness.
    let inner_rim = RIM - WALL / angle.cos();
    let core = rounded_bar(&mut stage.shapes, WALL, height + 4.0, inner_rim, round - WALL)?;
    let core = leaned(stage, &core, height, angle, round)?;
    let bucket = cut(&stage.shapes, &drafted, &[&core])?;
    // Each bucket rests where its wall meets the wall of the one below.
    let rise = WALL / angle.sin() + 1.0;
    stage.note("Height that each further bucket adds to the stack", rise, "mm");

    stage.step("Handle", "A wire bow at the rim of the first bucket.");
    let frame = Frame { origin: Vec3::Z * (height - 3.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let bow = Segment { curve: Curve::Circle { frame, radius: RIM + 0.4 }, start: 0.0, end: PI };
    let bow = wires(&mut stage.shapes, [&bow], 2.0)?;
    let left = Vec3::X * -(RIM + 14.0);
    let body = placed(stage, &bucket, left)?;
    stage.show("Bucket", Look::Red, body)?;
    let body = placed(stage, &bow, left)?;
    stage.show("Handle", Look::Steel, body)?;

    stage.step("Stack", "Three of them in one another, cut open from the front.");
    let shapes = &mut stage.shapes;
    let front = cuboid(shapes, &Frame { origin: Vec3::Y * -100.0, ..Frame::WORLD }, Vec3::new(200.0, 200.0, 400.0))?;
    let half = cut(shapes, &bucket, &[&front])?;
    let right = RIM + 14.0;
    for (number, look) in [(0, Look::Blue), (1, Look::Yellow), (2, Look::Green)] {
        let place = Vec3::new(right, 0.0, rise * f64::from(number));
        let body = placed(stage, &half, place)?;
        stage.show(format!("Stacked bucket {}", number + 1), look, body)?;
    }
    Ok(())
}

/// A bar from the floor at `from` up to `to`, with its lower edge rounded.
fn rounded_bar(shapes: &mut Shapes, from: f64, to: f64, radius: f64, round: f64) -> Result<Body> {
    let bar = rod(shapes, Vec3::Z * from, Vec3::Z * to, radius)?;
    let parts = topology(shapes, &bar)?;
    let floor = |edge: &echoes_kernel::Edge| (edge.curve.start_point().z - from).abs() < 0.1;
    let edges = (0..).zip(&parts.edges).filter(|(_, edge)| floor(edge)).map(|(number, _)| number).collect();
    let rounding = Rounding { edges, radius: Radius::Constant(round), smooth: false };
    fillet(shapes, &bar, &parts, &[rounding], true)
}

/// Leans the round wall of such a bar around the height of the rim, wider towards the top.
fn leaned(stage: &mut Stage, bar: &Body, height: f64, angle: f64, round: f64) -> Result<Body> {
    let surface = level(height);
    // The cylinder is the only face whose middle lies between the rounding and the rim.
    let wall = |c: Vec3| c.z > round + 1.0 && c.z < height + 3.0 && (c.z - height).abs() > 1.0;
    let slant = Slant::Whole(-angle);
    let step = Lean { choose: &wall, pull: Vec3::Z, around: Around::Plane(&surface), slant };
    lean(&mut stage.shapes, bar, &step)
}

fn placed(stage: &mut Stage, body: &Body, place: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: place, ..Matrix::IDENTITY })
}

/// The drafted bucket drawn by hand and turned: floor, rounding, straight flank up to the rim.
fn profile(shapes: &mut Shapes, height: f64, angle: f64, round: f64) -> Result<Body> {
    let (sine, cosine) = angle.sin_cos();
    // The middle of the rounding, as far from the floor as from the leaning flank.
    let middle = at(RIM - (height - round) * angle.tan() - round / cosine, round);
    let touch = middle + at(cosine, -sine) * round;
    let outline = border([
        line(at(0.0, 0.0), at(middle.x, 0.0))?,
        arc(middle, round, -FRAC_PI_2, -angle),
        line(touch, at(RIM, height))?,
        line(at(RIM, height), at(0.0, height))?,
        line(at(0.0, height), at(0.0, 0.0))?,
    ]);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
}
