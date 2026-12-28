// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wall of bricks in running bond: every brick shares parts of its faces with its neighbours.

use super::{placed, share};
use crate::draw::{block, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Result, Vec3, topology};

pub(super) const EXAMPLE: Example = Example {
    key: "brick_wall",
    name: "Brick wall in running bond",
    about: "The bricks of a wall are separate solids that only touch. For a simulation of the wall, each pair of \
            neighbours needs one face in common: where a brick lies on two others, its underside is divided between \
            them.",
    look_at: "One brick is pulled out. In the gap, the yellow faces are what it has in common with its six neighbours: \
              two ends, and below and above two parts each. Lines show where they end. \
              Change the shift of the courses.",
    variants: &["neighbours that share one common face, for simulation"],
    settings: &[
        Setting::length("shift", "Shift of every other course", 20.0, 8.0, 32.0),
        Setting::count("courses", "Courses", 4, 3, 6),
        Setting::count("bricks", "Bricks in a course", 4, 3, 5),
        Setting::length("pull", "How far the brick is pulled out", 40.0, 25.0, 60.0),
    ],
    build,
};

/// Length, depth and height of a brick.
const BRICK: Vec3 = Vec3::new(40.0, 20.0, 14.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (shift, pull) = (values.number("shift")?, values.number("pull")?);
    let (courses, count) = (values.count("courses")?, values.count("bricks")?);
    let width = BRICK.x * f64::from(count);

    stage.step("Lay the bricks", format!("{courses} courses; every other one begins with a brick of {shift} mm."));
    let mut bricks = Vec::new();
    // Three colours, so that no two bricks that touch have the same.
    let mut looks = Vec::new();
    // The number of the brick that will be pulled out: the second of the third course, or of the second.
    let mut chosen = 0;
    for course in 0..courses {
        let mut ends = vec![0.0];
        let first = if course % 2 == 1 { shift } else { BRICK.x };
        let mut joint = first;
        while joint < width - 0.1 {
            ends.push(joint);
            joint += BRICK.x;
        }
        ends.push(width);
        for (number, pair) in ends.windows(2).enumerate() {
            if course == courses - 2 && number == 1 {
                chosen = bricks.len() as u32;
            }
            let low = Vec3::new(pair[0], 0.0, BRICK.z * f64::from(course));
            let high = Vec3::new(pair[1], BRICK.y, BRICK.z * f64::from(course + 1));
            bricks.push(block(&mut stage.shapes, low, high)?);
            looks.push([Look::Copper, Look::Grey, Look::Wood][(2 * number + 2 * (course as usize % 2)) % 3]);
        }
    }

    stage.step("Common faces", "Wherever two bricks touch, they get one face in common, with the same triangles.");
    let wall = share(&mut stage.shapes, &bricks)?;
    // Upright joints: one less than bricks in each course. Flat joints: the joints of both courses divide them.
    let shifted = courses / 2;
    let upright = courses * (count - 1) + shifted;
    let flat = (courses - 1) * 2 * count;
    let area = f64::from(upright) * BRICK.y * BRICK.z + f64::from(courses - 1) * width * BRICK.y;
    wall.prove(stage, upright + flat, area)?;

    stage.step("Pull one out", "A brick comes forward. What it shared stays on the neighbours, drawn in yellow.");
    let prints = wall.prints(&mut stage.shapes, chosen, |_| true)?;
    let sides = topology(&stage.shapes, &prints)?.edges;
    let lines = wires(&mut stage.shapes, sides.iter().map(|edge| &edge.curve), 0.6)?;
    for ((number, brick), look) in (0..).zip(&wall.cells).zip(looks) {
        if number == chosen {
            let out = placed(stage, brick, Vec3::Y * -pull)?;
            stage.show("Brick pulled out", Look::Blue, out)?;
        } else {
            stage.show(format!("Brick {}", number + 1), look, brick.clone())?;
        }
    }
    stage.show("Common faces of the pulled brick", Look::Yellow, prints)?;
    stage.mark("Edges of the common faces", lines)
}
