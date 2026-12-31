// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The room where the middle of a gripper must not go: the obstacle summed with the box around the gripper.

use crate::draw::{block, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Matrix, Result, Vec3, cut, intersect, join, measure, moved, solid::minkowski};

pub(super) const EXAMPLE: Example = Example {
    key: "keep_out",
    name: "Keep-out room of a robot gripper",
    about: "A gripper moves past a fixture with a wall and a shelf. Its middle must stay outside the sum of the \
            fixture and the box around the gripper: then the gripper never meets the fixture. The path planner needs \
            only to keep one point out of one body.",
    look_at: "The room is shown clear around the fixture, and cut open beside it. Two grippers stand with their middles \
              on its border: they touch the fixture and do not go into it. Change the gripper.",
    variants: &["of two flat-faced bodies"],
    settings: &[
        Setting::length("wide", "Gripper along X", 30.0, 16.0, 44.0),
        Setting::length("deep", "Gripper along Y", 20.0, 12.0, 32.0),
        Setting::length("high", "Gripper along Z", 40.0, 24.0, 56.0),
        Setting::length("shelf", "Length of the shelf", 70.0, 45.0, 100.0),
    ],
    build,
};

/// Width of the fixture along Y, height of the wall, and the thickness of wall and shelf.
const SPAN: f64 = 80.0;
const TALL: f64 = 70.0;
const THICK: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wide, deep) = (values.number("wide")?, values.number("deep")?);
    let (high, shelf) = (values.number("high")?, values.number("shelf")?);

    stage.step("Fixture", "A wall of 70 mm with a shelf at its foot, both 10 mm thick.");
    let wall = block(&mut stage.shapes, Vec3::ZERO, Vec3::new(THICK, SPAN, TALL))?;
    let plate = block(&mut stage.shapes, Vec3::ZERO, Vec3::new(shelf, SPAN, THICK))?;
    let fixture = join(&stage.shapes, &[&wall, &plate])?;

    stage.step(
        "Box around the gripper",
        "Two fingers and a palm fill a box; its middle is the point that the robot steers.",
    );
    let half = Vec3::new(wide, deep, high) * 0.5;
    let around = block(&mut stage.shapes, -half, half)?;
    stage.tool("Box around the gripper", around.clone())?;

    stage.step("Sum", "The fixture summed with the box: the room that the middle must not enter.");
    let room = minkowski(&mut stage.shapes, &fixture, &around)?;
    let measured = measure(&stage.shapes, &room)?;
    let section = (shelf + wide) * (THICK + high) + (THICK + wide) * (TALL + high) - (THICK + wide) * (THICK + high);
    stage.proof("Volume of the room", measured.volume, "mm³", section * (SPAN + deep));

    stage.step("Grippers", "Two grippers with their middles on the border of the room.");
    let finger = Vec3::new(wide * 0.2, deep, high * 0.6);
    let left = block(&mut stage.shapes, -half, -half + finger)?;
    let right = block(
        &mut stage.shapes,
        Vec3::new(half.x - finger.x, -half.y, -half.z),
        Vec3::new(half.x, half.y, -half.z + finger.z),
    )?;
    let palm = block(&mut stage.shapes, Vec3::new(-half.x, -half.y, -half.z + finger.z - 1.0), half)?;
    let gripper = join(&stage.shapes, &[&left, &right, &palm])?;
    let places = [
        Vec3::new(THICK + half.x + (shelf - THICK) * 0.5, SPAN * 0.3, THICK + half.z),
        Vec3::new(THICK + half.x, SPAN * 0.75, TALL * 0.7),
    ];
    let mut shown = Vec::new();
    for place in places {
        let there = Matrix { origin: place, ..Matrix::IDENTITY };
        let one = moved(&mut stage.shapes, &gripper, &there)?;
        let into = intersect(&stage.shapes, &one, &fixture)?;
        let volume = if into.mesh.triangles.is_empty() { 0.0 } else { measure(&stage.shapes, &into)?.volume };
        stage.proof("Gripper inside the fixture", volume, "mm³", 0.0);
        shown.push(one);
    }

    stage.show("Fixture", Look::Steel, fixture.clone())?;
    stage.show("Grippers", Look::Yellow, together(&shown)?)?;
    stage.show("Keep-out room", Look::Clear, room.clone())?;

    stage.step("Cut open", "The room without the fixture, its front half taken off, moved to the front.");
    let front = block(&mut stage.shapes, Vec3::new(-100.0, -100.0, -100.0), Vec3::new(200.0, SPAN / 2.0, 200.0))?;
    let rest = cut(&stage.shapes, &room, &[&front])?;
    let rest = cut(&stage.shapes, &rest, &[&fixture])?;
    let aside = Matrix { origin: Vec3::new(0.0, -(SPAN + deep + 30.0), 0.0), ..Matrix::IDENTITY };
    let rest = moved(&mut stage.shapes, &rest, &aside)?;
    let inner = moved(&mut stage.shapes, &fixture, &aside)?;
    let shifted = moved(&mut stage.shapes, &front, &aside)?;
    let inner = cut(&stage.shapes, &inner, &[&shifted])?;
    stage.show("Room, cut open", Look::Red, rest)?;
    stage.show("Fixture inside", Look::Steel, inner)
}
