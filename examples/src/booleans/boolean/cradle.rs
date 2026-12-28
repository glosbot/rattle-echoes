// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A desk toy with five balls on strings that just touch each other.

use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Result, Vec3, cut, join, measure, moved, pieces, solid::sphere, turn};

pub(super) const EXAMPLE: Example = Example {
    key: "cradle",
    name: "Swinging balls",
    about: "The desk toy in which a lifted ball strikes a row of others. The balls touch each other in single points, and \
            a spare rod lies on the base and touches it along a line. Joined, such bodies stay bodies of their own.",
    look_at: "The frame is one solid of round bars and balls at its corners. The row of balls with their strings is \
              joined as well, and the kernel counts the parts that hang together. Lift more balls, or lift them higher.",
    variants: &[
        "bodies that touch in a line or a point",
        "join, two or many bodies",
        "join, flat faces",
        "join, round faces",
        "round faces that touch or share a surface",
    ],
    settings: &[
        Setting::angle("swing", "How far the end ball is lifted", 32.0, 10.0, 45.0),
        Setting::count("lifted", "Balls lifted at the left end", 1, 1, 2),
        Setting::length("ball", "Radius of the balls", 12.0, 9.0, 13.0),
    ],
    build,
};

/// Height of the top bars and of the middle of the hanging balls, half the depth of the frame, and the radius of its bars.
const TOP: f64 = 100.0;
const LOW: f64 = 30.0;
const DEEP: f64 = 36.0;
const BAR: f64 = 4.0;
/// Radius of a string.
const STRING: f64 = 0.6;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (swing, lifted, ball) = (values.angle("swing")?, values.count("lifted")?, values.number("ball")?);
    let reach = 6.0 * ball + 8.0;

    stage.step("Base", "A plate of wood with a low step under each row of posts.");
    let plate = block(
        &mut stage.shapes,
        Vec3::new(-reach - 12.0, -DEEP - 18.0, -14.0),
        Vec3::new(reach + 12.0, DEEP + 18.0, -4.0),
    )?;
    let mut slabs = vec![plate];
    for y in [-DEEP, DEEP] {
        let low = Vec3::new(-reach - 8.0, y - 8.0, -4.0);
        slabs.push(block(&mut stage.shapes, low, Vec3::new(reach + 8.0, y + 8.0, 0.0))?);
    }
    let base = join(&stage.shapes, &slabs.iter().collect::<Vec<_>>())?;

    stage
        .step("Frame", "Posts and bars of one thickness, with a ball of the same radius at each corner, as one solid.");
    let mut bars = Vec::new();
    for y in [-DEEP, DEEP] {
        for x in [-reach, reach] {
            let top = Vec3::new(x, y, TOP);
            bars.push(rod(&mut stage.shapes, Vec3::new(x, y, 0.0), top, BAR)?);
            bars.push(sphere(&mut stage.shapes, top, BAR)?);
        }
        bars.push(rod(&mut stage.shapes, Vec3::new(-reach, y, TOP), Vec3::new(reach, y, TOP), BAR)?);
    }
    let frame = join(&stage.shapes, &bars.iter().collect::<Vec<_>>())?;
    stage.show("Frame", Look::Steel, frame.clone())?;

    stage.step(
        "Balls on strings",
        "Each ball hangs on two strings from the two bars. Its neighbours touch it in a point.",
    );
    let mut hanging = Vec::new();
    let mut alone = 0.0;
    for number in 0..5u32 {
        let x = 2.0 * ball * (f64::from(number) - 2.0);
        let middle = Vec3::new(x, 0.0, LOW);
        let mut own = vec![sphere(&mut stage.shapes, middle, ball)?];
        for y in [-DEEP, DEEP] {
            own.push(rod(&mut stage.shapes, middle + Vec3::Z * (ball - 1.0), Vec3::new(x, y, TOP), STRING)?);
        }
        let mut pendulum = join(&stage.shapes, &own.iter().collect::<Vec<_>>())?;
        if number < lifted {
            // Swung about the line under the top bars from which it hangs.
            let pivot = Axis { origin: Vec3::new(x, 0.0, TOP), direction: Vec3::Y };
            let way = turn(&pivot, swing)?;
            pendulum = moved(&mut stage.shapes, &pendulum, &way)?;
            let at_rest = sphere(&mut stage.shapes, middle, ball)?;
            stage.before(format!("Ball {} at rest", number + 1), at_rest)?;
        }
        alone += measure(&stage.shapes, &pendulum)?.volume;
        hanging.push(pendulum);
    }
    let row = join(&stage.shapes, &hanging.iter().collect::<Vec<_>>())?;
    stage.proof("Volume of the five pendulums joined", measure(&stage.shapes, &row)?.volume, "mm³", alone);
    stage.proof("Parts that hang together", pieces(&row)?.len() as f64, "", 5.0);
    // The strings end at the surface of the bars and not inside them.
    let row = cut(&stage.shapes, &row, &[&frame])?;
    stage.show("Balls and strings", Look::Aluminium, row)?;

    stage.step("A spare rod", "A rod of 8 mm lies on the base in front: it touches the plate along one line.");
    let (half, front) = (reach * 0.6, -DEEP - 13.0);
    let lying = rod(&mut stage.shapes, Vec3::new(-half, front, 0.0), Vec3::new(half, front, 0.0), 4.0)?;
    let stacked = join(&stage.shapes, &[&base, &lying])?;
    let apart = measure(&stage.shapes, &base)?.volume + measure(&stage.shapes, &lying)?.volume;
    stage.proof("Volume of base and rod joined", measure(&stage.shapes, &stacked)?.volume, "mm³", apart);
    stage.show("Base", Look::Wood, base)?;
    stage.show("Spare rod", Look::Brass, lying)
}
