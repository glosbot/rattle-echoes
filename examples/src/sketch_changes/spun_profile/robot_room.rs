// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The room that a small robot arm needs when it turns on its base.

use super::{drawn, outlines, turned};
use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Result, Vec3, join};

pub(super) const EXAMPLE: Example = Example {
    key: "robot_room",
    name: "Room of a robot arm",
    about: "A robot arm turns all the way round on its base. A guard around it has to keep clear of every place that \
            any part of it can reach: that room is the largest outline of the arm, turned around the base axis. The \
            upper arm and the forearm are at a slant, so their outlines are curved.",
    look_at: "The clear half dome behind the arm is the swept room, the orange wires are its outline. Bend the shoulder \
              and the elbow and see how the room changes its shape, and where the arm itself makes its edge.",
    variants: &["largest outline of a turned body, for lathes"],
    settings: &[
        Setting::angle("shoulder", "Upper arm from the vertical", 40.0, 10.0, 70.0),
        Setting::angle("elbow", "Forearm from the vertical", 100.0, 60.0, 140.0),
        Setting::length("reach", "Length of the forearm", 80.0, 60.0, 110.0),
    ],
    build,
};

const AXIS: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
const SHOULDER: f64 = 62.0;
const UPPER: f64 = 90.0;
const BASE: f64 = 34.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let way = |angle: f64| Vec3::new(angle.to_radians().sin(), 0.0, angle.to_radians().cos());
    let reach = values.number("reach")?;
    let shoulder = Vec3::Z * SHOULDER;
    let elbow = shoulder + way(values.number("shoulder")?) * UPPER;
    let forearm = way(values.number("elbow")?);
    let wrist = elbow + forearm * reach;

    stage.step("Arm", "Base, column, shoulder, upper arm, elbow, forearm, wrist and a two-finger gripper.");
    let joints = [shoulder, elbow, wrist];
    let body = arm(stage, joints, forearm)?;
    stage.show("Robot arm", Look::Yellow, body.clone())?;

    stage.step("Outline", "The largest distance from the base axis at every height.");
    let found = outlines(&stage.shapes, &body, &AXIS)?;
    let right = drawn(&mut stage.shapes, &found, &AXIS, Vec3::X, 1.1)?;
    let left = drawn(&mut stage.shapes, &found, &AXIS, -Vec3::X, 1.1)?;
    stage.mark("Outline, right", right)?;
    stage.mark("Outline, left", left)?;

    stage.step("Swept room", "The outline turned around the axis, only the half behind the arm.");
    let room = turned(&mut stage.shapes, &found, &AXIS, Vec3::X, 0.0, 180.0)?;
    stage.show("Swept room, back half", Look::Clear, room)?;

    // The highest place of the arm is the highest place of its room
    let top = found.iter().flatten().flat_map(|piece| [piece.start_point().x, piece.end_point().x]);
    let top = top.fold(0.0, f64::max);
    let highest = body.mesh.points.iter().map(|p| p.z).fold(0.0, f64::max);
    stage.note("Height of the room", top, "mm");
    stage.note("Highest point of the arm's mesh", highest, "mm");
    let widest = found.iter().flatten().map(|piece| piece.start_point().y.max(piece.end_point().y));
    stage.note("Radius that the arm sweeps", widest.fold(0.0, f64::max), "mm");
    Ok(())
}

/// The arm between its joints.
fn arm(stage: &mut Stage, [shoulder, elbow, wrist]: [Vec3; 3], forearm: Vec3) -> Result<Body> {
    let across = |half: f64| Vec3::Y * half;
    let mut body = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * 14.0, BASE)?;
    let pieces = [
        rod(&mut stage.shapes, Vec3::Z * 12.0, shoulder, 16.0)?,
        rod(&mut stage.shapes, shoulder - across(20.0), shoulder + across(20.0), 14.0)?,
        rod(&mut stage.shapes, shoulder, elbow, 8.5)?,
        rod(&mut stage.shapes, elbow - across(15.0), elbow + across(15.0), 11.5)?,
        rod(&mut stage.shapes, elbow, wrist, 6.5)?,
        rod(&mut stage.shapes, wrist - across(12.0), wrist + across(12.0), 8.0)?,
    ];
    for piece in pieces {
        body = join(&stage.shapes, &[&body, &piece])?;
    }
    gripper(stage, body, wrist, forearm)
}

/// A palm and two fingers that point on along the forearm.
fn gripper(stage: &mut Stage, mut body: Body, wrist: Vec3, along: Vec3) -> Result<Body> {
    let side = along.cross(Vec3::Y);
    let palm = rod(&mut stage.shapes, wrist, wrist + along * 16.0, 7.0)?;
    body = join(&stage.shapes, &[&body, &palm])?;
    let cross = block(&mut stage.shapes, Vec3::new(-5.0, -11.0, 0.0), Vec3::new(5.0, 11.0, 5.0))?;
    let place = |at: Vec3| echoes_kernel::Matrix { origin: at, x: side, y: Vec3::Y, z: along };
    let cross = echoes_kernel::moved(&mut stage.shapes, &cross, &place(wrist + along * 13.0))?;
    body = join(&stage.shapes, &[&body, &cross])?;
    for y in [-8.0, 8.0] {
        let finger = block(&mut stage.shapes, Vec3::new(-4.0, y - 2.0, 0.0), Vec3::new(4.0, y + 2.0, 18.0))?;
        let finger = echoes_kernel::moved(&mut stage.shapes, &finger, &place(wrist + along * 17.0))?;
        body = join(&stage.shapes, &[&body, &finger])?;
    }
    Ok(body)
}
