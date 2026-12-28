// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A spiral stair: the handrail and the two beams under the steps run beside the line on which one walks.

use crate::draw::{level, line, raise, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Helix, Segment},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "spiral_stair",
    name: "Spiral stair",
    about: "The line on which one walks is a helix. The inner and the outer beam of the stair are curves beside it in \
            space: half the width to each side, at the same height everywhere. The handrail is the outer one, lifted.",
    look_at: "Make the stair wider or steeper: the beams and the handrail follow the walking line. The orange curve is \
              the walking line itself. The length of the outer beam is checked against the formula for a helix.",
    variants: &["beside a curve, in a plane and in space"],
    settings: &[
        Setting::length("width", "Width of the stair", 60.0, 44.0, 76.0),
        Setting::length("pitch", "Height of one turn", 150.0, 120.0, 190.0),
        Setting::factor("turns", "Turns", 1.25, 0.75, 1.75),
    ],
    build,
};

/// Radius of the walking line, height of a step, height of the handrail above the beam.
const WALK: f64 = 62.0;
const RISE: f64 = 10.0;
const HAND: f64 = 48.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, pitch) = (values.number("width")?, values.number("pitch")?);
    let turns = values.number("turns")?;
    let walk = Helix::cylinder(Frame::WORLD, WALK, pitch, turns)?.segment(1e-7)?;
    // The helix turns counter-clockwise, so a distance above 0 goes outwards.
    let inner = walk.offset(Vec3::Z, -width / 2.0, 1e-7)?;
    let outer = walk.offset(Vec3::Z, width / 2.0, 1e-7)?;
    let long = |piece: &Segment| match &piece.curve {
        Curve::Spline(spline) => Ok(spline.length(piece.start, piece.end)),
        _ => Err(Error::broken("a curve beside a helix is a spline")),
    };
    let formula = |radius: f64| turns * (TAU * radius).hypot(pitch);
    stage.proof("Length of the outer beam", long(&outer)?, "mm", formula(WALK + width / 2.0));
    stage.proof("Length of the inner beam", long(&inner)?, "mm", formula(WALK - width / 2.0));
    let height = pitch * turns;

    stage.step("Floor and column", "A round floor and the column in the middle.");
    let top = Vec3::Z * (height + HAND + 8.0);
    let floor = rod(&mut stage.shapes, Vec3::Z * -16.0, Vec3::Z * -2.0, WALK + width / 2.0 + 14.0)?;
    stage.show("Floor", Look::Grey, floor)?;
    let column = rod(&mut stage.shapes, Vec3::Z * -2.0, top, WALK - width / 2.0 - 14.0)?;
    stage.show("Column", Look::Aluminium, column)?;

    stage.step("Beams", "The two curves beside the walking line, as round beams of 7 mm.");
    let body = wires(&mut stage.shapes, [&inner], 7.0)?;
    stage.show("Inner beam", Look::Steel, body)?;
    let body = wires(&mut stage.shapes, [&outer], 7.0)?;
    stage.show("Outer beam", Look::Steel, body)?;

    stage.step("Steps", "A wooden step every 10 mm of height, from beam to beam.");
    let count = (height / RISE).floor() as u32;
    for k in 0..count {
        let angle = TAU * f64::from(k) * RISE / pitch;
        let turn = TAU * RISE / pitch * 0.92;
        let ray = |radius: f64, a: f64| Vec3::new(a.cos(), a.sin(), 0.0) * radius;
        let [near, far] = [WALK - width / 2.0 - 15.0, WALK + width / 2.0 + 2.0];
        let arc = |radius: f64, from: f64, to: f64| Segment {
            curve: Curve::Circle { frame: Frame::WORLD, radius },
            start: from,
            end: to,
        };
        let outline = vec![
            (0, line(ray(near, angle), ray(far, angle))?),
            (1, arc(far, angle, angle + turn)),
            (2, line(ray(far, angle + turn), ray(near, angle + turn))?),
            (3, arc(near, angle + turn, angle)),
        ];
        let body = raise(&mut stage.shapes, &level(f64::from(k) * RISE + 3.0), &[outline], 4.0)?;
        stage.show(format!("Step {}", k + 1), Look::Wood, body)?;
    }

    stage.step("Handrail", "The outer curve once more, 48 mm higher, on a post at every second step.");
    let lifted = Helix::cylinder(level(HAND), WALK, pitch, turns)?.segment(1e-7)?;
    let rail = lifted.offset(Vec3::Z, width / 2.0, 1e-7)?;
    let body = wires(&mut stage.shapes, [&rail], 6.5)?;
    stage.show("Handrail", Look::Brass, body)?;
    let mut posts = Vec::new();
    for k in (0..count).step_by(2) {
        // A curve beside another one keeps its parameters: here the angle.
        let angle = (TAU * f64::from(k) * RISE / pitch).clamp(outer.start, outer.end);
        let foot = outer.curve.point(angle);
        posts.push(rod(&mut stage.shapes, foot + Vec3::Z * 3.0, foot + Vec3::Z * (HAND - 2.0), 2.0)?);
    }
    stage.show("Posts", Look::Steel, crate::draw::together(&posts)?)?;

    stage.step("Walking line", "The curve from which all the others come, a little above the steps.");
    let above = Helix::cylinder(level(12.0), WALK, pitch, turns)?.segment(1e-7)?;
    let body = wires(&mut stage.shapes, [&above], 2.5)?;
    stage.mark("Walking line", body)
}
