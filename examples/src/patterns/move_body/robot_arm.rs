// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A robot arm: every part is made standing straight up and then turned, joint after joint.

use crate::draw::{arc, at, block, border, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    solid::{End, cone},
    turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "robot_arm",
    name: "Robot arm",
    about: "An arm with four joints. Its parts are modelled in one straight pose. Each is then moved by one matrix: \
            the turn of its own joint, followed by the turns of all joints below it. The gripper ends up where the \
            angles say, and a formula with those angles gives the same place.",
    look_at: "Turn one joint at a time and see what moves with it. Switch on the straight arm to see where the parts \
              were made. The notes compare where the cube is with where the formula puts it.",
    variants: &["by a matrix, around an axis"],
    settings: &[
        Setting::angle("base", "Turn of the base", 15.0, -90.0, 90.0),
        Setting::angle("shoulder", "Shoulder", 30.0, -30.0, 50.0),
        Setting::angle("elbow", "Elbow", 62.0, 0.0, 90.0),
        Setting::angle("wrist", "Wrist", 35.0, -45.0, 45.0),
    ],
    build,
};

/// The height of the shoulder, and the lengths from joint to joint and from the wrist to the middle of the cube.
const SHOULDER: f64 = 110.0;
const UPPER: f64 = 200.0;
const FORE: f64 = 170.0;
const HAND: f64 = 85.0;
/// The edge of the cube in the gripper.
const CUBE: f64 = 34.0;

/// A flat link with round ends from one height to another, from `y` to `y + thick`.
fn link(shapes: &mut Shapes, from: f64, to: f64, half: f64, y: f64, thick: f64) -> Result<Body> {
    let outline = border([
        arc(at(0.0, from), half, PI, 2.0 * PI),
        line(at(half, from), at(half, to))?,
        arc(at(0.0, to), half, 0.0, PI),
        line(at(-half, to), at(-half, from))?,
    ]);
    let place = Frame { origin: Vec3::Y * (y + thick), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    raise(shapes, &place, &[outline], thick)
}

/// The pin of a joint, across the arm.
fn pin(shapes: &mut Shapes, z: f64, radius: f64, half: f64) -> Result<Body> {
    rod(shapes, Vec3::new(0.0, -half, z), Vec3::new(0.0, half, z), radius)
}

type Group = Vec<(&'static str, Look, Body)>;

/// The four moving groups in the straight pose: turret, upper arm, forearm and hand.
fn parts(shapes: &mut Shapes) -> Result<[Group; 4]> {
    let elbow = SHOULDER + UPPER;
    let wrist = elbow + FORE;
    let deck = rod(shapes, Vec3::Z * 30.0, Vec3::Z * 52.0, 62.0)?;
    let mut cheeks = vec![deck];
    for y in [-52.0, 34.0] {
        cheeks.push(link(shapes, 60.0, SHOULDER, 30.0, y, 18.0)?);
    }
    let turret = join(shapes, &cheeks.iter().collect::<Vec<_>>())?;
    let upper = [-32.0, 20.0].map(|y| link(shapes, SHOULDER, elbow, 24.0, y, 12.0));
    let upper = together(&upper.into_iter().collect::<Result<Vec<_>>>()?)?;
    let fore = link(shapes, elbow, wrist, 17.0, -16.0, 32.0)?;

    let z = wrist + HAND;
    let palm = block(shapes, Vec3::new(-38.0, -30.0, z - 48.0), Vec3::new(38.0, 30.0, z - 28.0))?;
    let mut hand = vec![palm];
    for side in [-1.0, 1.0] {
        let (inner, outer): (f64, f64) = (side * (CUBE / 2.0 + 0.1), side * (CUBE / 2.0 + 11.0));
        let low = Vec3::new(inner.min(outer), -12.0, z - 30.0);
        hand.push(block(shapes, low, Vec3::new(inner.max(outer), 12.0, z + 14.0))?);
    }
    for y in [-30.0, 18.0] {
        hand.push(link(shapes, wrist, wrist + 38.0, 15.0, y, 12.0)?);
    }
    let hand = join(shapes, &hand.iter().collect::<Vec<_>>())?;

    let half = Vec3::new(CUBE, CUBE, CUBE) * 0.5;
    let cube = block(shapes, Vec3::Z * z - half, Vec3::Z * z + half)?;
    let black = Look::Black;
    Ok([
        vec![("Turret", Look::Grey, turret), ("Shoulder pin", black, pin(shapes, SHOULDER, 20.0, 58.0)?)],
        vec![("Upper arm", Look::Yellow, upper), ("Elbow pin", black, pin(shapes, elbow, 16.0, 40.0)?)],
        vec![("Forearm", Look::Yellow, fore), ("Wrist pin", black, pin(shapes, wrist, 11.0, 38.0)?)],
        vec![("Gripper", Look::Steel, hand), ("Cube", Look::Red, cube)],
    ])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (yaw, shoulder) = (values.angle("base")?, values.angle("shoulder")?);
    let (elbow, wrist) = (values.angle("elbow")?, values.angle("wrist")?);

    stage.step("Foot", "A heavy round foot that stands still, with holes for four screws.");
    let shapes = &mut stage.shapes;
    let (low, high) = (End { centre: Vec3::ZERO, radius: 110.0 }, End { centre: Vec3::Z * 30.0, radius: 82.0 });
    let foot = cone(shapes, low, high)?;
    let mut holes = Vec::new();
    for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let p = Vec3::new(x * 66.0, y * 66.0, -1.0);
        holes.push(rod(shapes, p, p + Vec3::Z * 40.0, 7.0)?);
    }
    let foot = cut(shapes, &foot, &holes.iter().collect::<Vec<_>>())?;
    stage.show("Foot", Look::Blue, foot)?;

    stage.step("Arm, straight up", "Turret, upper arm, forearm and gripper are made in one upright pose.");
    let groups = parts(&mut stage.shapes)?;
    let cube = groups[3][1].2.clone();
    let straight = groups.iter().flatten().map(|(.., body)| body.clone()).collect::<Vec<_>>();
    stage.before("The straight arm", together(&straight)?)?;

    stage.step("Joints", "Each joint is a turn about its pin, and every part above it takes that turn along.");
    let across = |z: f64, angle: f64| turn(&Axis { origin: Vec3::Z * z, direction: Vec3::Y }, angle);
    let spin = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, yaw)?;
    // Each matrix is the joint's own turn, then the turn of the joint below it, and so on down to the base.
    let first = across(SHOULDER, shoulder)?.then(&spin);
    let second = across(SHOULDER + UPPER, elbow)?.then(&first);
    let third = across(SHOULDER + UPPER + FORE, wrist)?.then(&second);
    let chain: [Matrix; 4] = [spin, first, second, third];
    let mut placed = None;
    for (group, matrix) in groups.into_iter().zip(chain) {
        for (name, look, body) in group {
            let body = moved(&mut stage.shapes, &body, &matrix)?;
            if name == "Cube" {
                placed = Some(measure(&stage.shapes, &body)?);
            }
            stage.show(name, look, body)?;
        }
    }

    stage.step("Where the cube is", "The angles add up along the arm: a second way to the same place.");
    let angles = [shoulder, shoulder + elbow, shoulder + elbow + wrist];
    let out: f64 = [UPPER, FORE, HAND].iter().zip(angles).map(|(l, a)| l * a.sin()).sum();
    let up: f64 = [UPPER, FORE, HAND].iter().zip(angles).map(|(l, a)| l * a.cos()).sum();
    if let Some(placed) = placed {
        stage.proof("Cube, sideways", placed.centre.x, "mm", out * yaw.cos());
        stage.proof("Cube, to the back", placed.centre.y, "mm", out * yaw.sin());
        stage.proof("Cube, height", placed.centre.z, "mm", SHOULDER + up);
        let before = measure(&stage.shapes, &cube)?.volume;
        stage.proof("Volume of the cube after all turns", placed.volume, "mm³", before);
    }
    Ok(())
}
