// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A spiral staircase: every step is the first one, turned a little further around the column and lifted by one rise.

use crate::draw::{arc, at, border, level, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Result, Shapes, Vec3, measure,
    pattern::{copies, screw},
};

pub(super) const EXAMPLE: Example = Example {
    key: "spiral_stair",
    name: "Spiral staircase",
    about: "A staircase in the least room: one step around a column, then the same step again, turned and lifted. The \
            posts of the railing and the pieces of the handrail are copied with the same places, so they always fit \
            their steps.",
    look_at: "The yellow step, post and piece of rail at the bottom are the ones that are drawn. Turn the angle from \
              step to step and the rise, add steps, or let the stair turn the other way.",
    variants: &["on a staircase"],
    settings: &[
        Setting::count("steps", "Steps", 14, 8, 18),
        Setting::angle("angle", "Turn from step to step", 24.0, 18.0, 30.0),
        Setting::length("rise", "Rise from step to step", 180.0, 150.0, 210.0),
        Setting::switch("right", "Turns to the right on the way up", false),
    ],
    build,
};

/// Radius of the column, of a step and of the circle of the posts.
const COLUMN: f64 = 70.0;
const OUTER: f64 = 800.0;
const RAIL_AT: f64 = 750.0;
/// Thickness of a step and height of the handrail above the step.
const THICK: f64 = 50.0;
const HAND: f64 = 900.0;
/// Where the first step points, from the x axis: to the front left, so that the flight runs up behind the column.
const FIRST: f64 = -2.4;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let steps = values.count("steps")?;
    let rise = values.number("rise")?;
    let angle = values.angle("angle")? * if values.is_on("right")? { -1.0 } else { 1.0 };
    let top = f64::from(steps) * rise;

    stage.step("Floor and column", "A round floor and a steel column that carries all steps.");
    let floor = rod(&mut stage.shapes, Vec3::Z * -30.0, Vec3::ZERO, OUTER + 100.0)?;
    stage.show("Floor", Look::Grey, floor)?;
    let column = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * (top + HAND + 60.0), COLUMN)?;
    stage.show("Column", Look::Steel, column)?;

    stage.step("One step", "A piece of a ring, a little wider than the turn from step to step, so that steps overlap.");
    let width = angle.abs() + 0.07;
    let (from, to) = (FIRST - width / 2.0, FIRST + width / 2.0);
    let out = |radius: f64, a: f64| at(radius * a.cos(), radius * a.sin());
    let inner = arc(at(0.0, 0.0), COLUMN + 1.0, from, to).reversed();
    let outline = border([
        line(out(COLUMN + 1.0, from), out(OUTER, from))?,
        arc(at(0.0, 0.0), OUTER, from, to),
        line(out(OUTER, to), out(COLUMN + 1.0, to))?,
        inner,
    ]);
    let tread = raise(&mut stage.shapes, &level(rise - THICK), &[outline], THICK)?;
    stage.show("The step that is drawn", Look::Yellow, tread.clone())?;

    stage.step(
        "Staircase",
        format!("{steps} steps: each one {:.0} degrees further and {rise:.0} mm higher.", angle.abs().to_degrees()),
    );
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let places = screw(&axis, steps, angle, rise, false)?;
    let treads = copies(&mut stage.shapes, &tread, &places)?;
    let one = measure(&stage.shapes, &tread)?.volume;
    let others = together(&treads[1..])?;
    stage.proof("Volume of the copies", measure(&stage.shapes, &others)?.volume, "mm³", f64::from(steps - 1) * one);
    let highest = measure(&stage.shapes, &others)?.high.z;
    stage.proof("Height of the top step", highest, "mm", top);
    stage.note("Turned from the first step to the last", f64::from(steps - 1) * angle.abs().to_degrees(), "deg");
    stage.show("Steps", Look::Wood, others)?;

    stage.step("Posts", "A thin post near the outer edge of the first step, copied to the same places.");
    let foot = out(RAIL_AT, FIRST) + Vec3::Z * rise;
    let post = rod(&mut stage.shapes, foot, foot + Vec3::Z * HAND, 16.0)?;
    let knob = rod(&mut stage.shapes, foot + Vec3::Z * (HAND - 40.0), foot + Vec3::Z * (HAND + 30.0), 32.0)?;
    show_pattern(stage, ("The post that is drawn", "Posts", Look::Black), &post, &places)?;
    show_pattern(stage, ("The knob that is drawn", "Knobs", Look::Brass), &knob, &places)?;

    stage.step("Handrail", "One straight piece from the first knob to the next, copied one time less than the steps.");
    let next = places[1].point(foot);
    let way = (next - foot).unit().unwrap_or(Vec3::X);
    let lift = Vec3::Z * HAND;
    let piece = rod(&mut stage.shapes, foot + lift + way * 22.0, next + lift - way * 22.0, 22.0)?;
    show_pattern(stage, ("The rail that is drawn", "Handrail", Look::Red), &piece, &places[..places.len() - 1])
}

/// Shows the original in yellow and the copies as one part of their own.
fn show_pattern(
    stage: &mut Stage,
    (first, rest, look): (&str, &str, Look),
    body: &Body,
    places: &[echoes_kernel::Matrix],
) -> Result<()> {
    let shapes: &mut Shapes = &mut stage.shapes;
    let made = copies(shapes, body, &places[1..])?;
    let made = together(&made)?;
    stage.show(first, Look::Yellow, body.clone())?;
    stage.show(rest, look, made)
}
