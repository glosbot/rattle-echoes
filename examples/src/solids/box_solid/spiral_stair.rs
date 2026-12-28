// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A spiral stair of boxes: each one has axes of its own, and the beams of the handrail lean in space.

use crate::draw::{circle, level, raise, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Error, Frame, Result, Vec3, join, measure, solid::cuboid};

pub(super) const EXAMPLE: Example = Example {
    key: "spiral_stair",
    name: "Spiral stair",
    about: "A spiral stair, one tenth of its real size. Column, steps, posts and handrail are all boxes. Each box gets its \
            own directions: a step points away from the column, and a beam of the handrail leans from the top of one \
            post to the next.",
    look_at: "Follow the handrail: no two of its beams point the same way. Change the turn from step to step, and the column \
              twists with the steps.",
    variants: &["along any axes"],
    settings: &[
        Setting::count("steps", "Steps", 16, 6, 24),
        Setting::angle("turn", "Turn from step to step", 24.0, 15.0, 32.0),
        Setting::length("rise", "Height of one step", 18.0, 14.0, 22.0),
        Setting::length("reach", "Length of a step", 90.0, 60.0, 120.0),
    ],
    build,
};

/// The side of the square column, and how wide and thick a step is.
const COLUMN: f64 = 22.0;
const WIDE: f64 = 30.0;
const THICK: f64 = 4.0;
/// How high the handrail runs above the steps, and the sides of its beams and of the posts.
const RAIL: f64 = 90.0;
const BEAM: f64 = 6.0;
const POST: f64 = 3.5;
/// The box on top of a post, in which two beams meet.
const CAP: Vec3 = Vec3::new(9.0, 9.0, 16.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, turn) = (values.count("steps")?, values.angle("turn")?);
    let (rise, reach) = (values.number("rise")?, values.number("reach")?);
    // The way in which a step points. The last one points to the front.
    let outwards = |number: u32| {
        let angle = turn * (f64::from(number) - f64::from(count - 1)) - 1.0;
        Vec3::new(angle.cos(), angle.sin(), 0.0)
    };

    stage.step("Floor", "A round plate to stand on.");
    let floor = raise(&mut stage.shapes, &level(-6.0), &[circle(Vec3::ZERO, reach + 25.0)], 6.0)?;
    stage.show("Floor", Look::Grey, floor)?;

    let degrees = values.number("turn")?;
    stage.step(
        "Column",
        format!("{count} boxes on top of each other, each turned by {degrees} degrees more than the one below."),
    );
    let mut blocks = Vec::new();
    for number in 0..count {
        let middle = Vec3::Z * (rise * (f64::from(number) + 0.5));
        let place = frame(middle, Vec3::Z, outwards(number))?;
        blocks.push(cuboid(&mut stage.shapes, &place, Vec3::new(COLUMN, COLUMN, rise))?);
    }
    let column = join(&stage.shapes, &blocks.iter().collect::<Vec<_>>())?;
    let volume = measure(&stage.shapes, &column)?.volume;
    stage.proof("Volume of the column", volume, "mm³", COLUMN * COLUMN * rise * f64::from(count));
    stage.show("Column", Look::Black, column)?;

    stage.step("Steps", format!("Each is a box of {reach} x 30 x 4 mm. Its long side points away from the column."));
    let mut steps = Vec::new();
    let mut posts = Vec::new();
    let mut tops = Vec::new();
    for number in 0..count {
        let (out, top) = (outwards(number), Vec3::Z * (rise * f64::from(number + 1)));
        let inner = COLUMN / 2.0;
        let middle = out * (inner + reach / 2.0) + top - Vec3::Z * (THICK / 2.0);
        steps.push(cuboid(&mut stage.shapes, &frame(middle, Vec3::Z, out)?, Vec3::new(reach, WIDE, THICK))?);
        // A post ends where its cap begins.
        let long = RAIL - CAP.z / 2.0;
        let foot = out * (inner + reach - 6.0) + top;
        let place = frame(foot + Vec3::Z * (long / 2.0), Vec3::Z, out)?;
        posts.push(cuboid(&mut stage.shapes, &place, Vec3::new(POST, POST, long))?);
        tops.push(foot + Vec3::Z * RAIL);
    }
    let volume = measure(&stage.shapes, &steps[0])?.volume;
    stage.proof("Volume of one step", volume, "mm³", reach * WIDE * THICK);
    stage.show("Steps", Look::Wood, together(&steps)?)?;

    stage.step(
        "Handrail",
        "One beam from post to post. Its long side is the way between their tops, so it leans and turns at once. A small \
         box on every post closes the corner.",
    );
    let mut beams: Vec<Body> = Vec::new();
    for (number, top) in (0..).zip(&tops) {
        beams.push(cuboid(&mut stage.shapes, &frame(*top, Vec3::Z, outwards(number))?, CAP)?);
    }
    for ends in tops.windows(2) {
        let way = ends[1] - ends[0];
        let size = Vec3::new(BEAM, BEAM, way.length());
        let place = frame((ends[0] + ends[1]) * 0.5, way, Vec3::Z)?;
        beams.push(cuboid(&mut stage.shapes, &place, size)?);
    }
    let rail = join(&stage.shapes, &beams.iter().collect::<Vec<_>>())?;
    let slope = (tops[1] - tops[0]).unit().map_or(0.0, |way| way.z.asin().to_degrees());
    stage.note("Slope of the handrail", slope, "deg");
    stage.show("Posts", Look::Steel, together(&posts)?)?;
    stage.show("Handrail", Look::Red, rail)
}

/// The directions of a box: its height along `up`, and its first side as near to `first` as the right angle lets it.
fn frame(middle: Vec3, up: Vec3, first: Vec3) -> Result<Frame> {
    Frame::new(middle, up, first).ok_or_else(|| Error::argument("a box needs two directions"))
}
