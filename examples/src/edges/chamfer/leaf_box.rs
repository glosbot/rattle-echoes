// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A leaf-shaped box with a lid: every edge is a spline, and the bevels along them meet in the points of the leaf.

use super::bevel;
use crate::draw::{border, level, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    cut,
    edge::BevelSize,
    join, measure, moved,
    sketch::Border,
};

pub(super) const EXAMPLE: Example = Example {
    key: "leaf_box",
    name: "Leaf-shaped box with lid",
    about: "A small box whose outline is a leaf: two free curves that meet in two points. The bevels follow the curves \
            and meet in a sharp edge at both points, outside at the rim, inside at the mouth of the pocket, and at the \
            foot of the grip on the lid, where a bevel adds material.",
    look_at: "Look at the two points of the leaf: outside the bevels are cut to each other in a mitre, and in the pocket \
              they run on into the corner until they meet. Then hide the box and look at the foot of the grip.",
    variants: &["along an ellipse or a spline", "two bevels that meet in a mitre", "two distances"],
    settings: &[
        Setting::length("rim", "Bevel of the outer rim", 1.8, 1.0, 2.2),
        Setting::length("mouth", "Bevel of the mouth of the pocket", 1.2, 0.5, 1.6),
        Setting::length("foot", "Height of the bevel at the foot of the grip", 2.5, 1.0, 3.0),
        Setting::length("belly", "How far the leaf bulges to each side", 24.0, 21.0, 27.0),
    ],
    build,
};

/// Half length and height of the box, the floor below the pocket, and the thickness of the lid.
const LONG: f64 = 45.0;
const HIGH: f64 = 16.0;
const FLOOR: f64 = 3.0;
const LID: f64 = 4.0;
/// The pocket, the plug of the lid and its grip are the same leaf, made smaller.
const POCKET: f64 = 0.78;
const PLUG: f64 = 0.76;
const GRIP: f64 = 0.32;
/// How far the lid floats above the box.
const LIFT: f64 = 22.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (rim, mouth) = (values.number("rim")?, values.number("mouth")?);
    let (foot, belly) = (values.number("foot")?, values.number("belly")?);

    stage.step(
        "Box",
        format!("A leaf {} mm long and {} mm wide, {HIGH} mm high, with a pocket.", 2.0 * LONG, 2.0 * belly),
    );
    let shapes = &mut stage.shapes;
    let outer = raise(shapes, &level(0.0), &[leaf(1.0, belly)], HIGH)?;
    let inner = raise(shapes, &level(FLOOR), &[leaf(POCKET, belly)], HIGH)?;
    let blank = cut(shapes, &outer, &[&inner])?;
    stage.before("Box with sharp edges", blank.clone())?;

    stage.step("Mouth", format!("A bevel of {mouth} mm around the pocket makes the lid slip in."));
    // The middle of a side of the leaf lies at `belly` times its size
    let side = |p: Vec3, size: f64| (p.y.abs() - belly * size).abs() < 0.01;
    let shapes = &mut stage.shapes;
    let opened =
        bevel(shapes, &blank, &|_| true, &[(&|p| p.z > HIGH - 0.01 && side(p, POCKET), BevelSize::Equal(mouth))])?;
    let lost = measure(shapes, &blank)?.volume - measure(shapes, &opened)?.volume;
    stage.proof("Material that the mouth takes", lost, "mm³", around(POCKET, belly, mouth, mouth));

    stage.step("Rim", format!("The outer rim gets {rim} mm above and 1 mm below."));
    let shapes = &mut stage.shapes;
    let done = bevel(
        shapes,
        &opened,
        &|_| true,
        &[
            (&|p| p.z > HIGH - 0.01 && side(p, 1.0), BevelSize::Equal(rim)),
            (&|p| p.z < 0.01 && side(p, 1.0), BevelSize::Equal(1.0)),
        ],
    )?;
    stage.show("Box", Look::Wood, done)?;

    stage.step(
        "Lid",
        format!("A leaf with a plug below and a grip above. The bevel at the foot of the grip is 1.5 mm wide and {foot} mm high."),
    );
    let shapes = &mut stage.shapes;
    let plate = raise(shapes, &level(0.0), &[leaf(1.0, belly)], LID)?;
    let plug = raise(shapes, &level(-3.0), &[leaf(PLUG, belly)], 3.5)?;
    let grip = raise(shapes, &level(LID - 0.5), &[leaf(GRIP, belly)], 9.5)?;
    let sharp = join(shapes, &[&plate, &plug, &grip])?;
    let top = |centre: Vec3| (centre.z - LID).abs() < 0.01;
    let low = |p: Vec3| (p.z - LID).abs() < 0.01 && side(p, GRIP);
    let size = BevelSize::Two { first: 1.5, second: foot, flipped: false };
    let footed = bevel(shapes, &sharp, &top, &[(&low, size)])?;
    let added = measure(shapes, &footed)?.volume - measure(shapes, &sharp)?.volume;
    stage.proof("Material that the foot adds", added, "mm³", around(GRIP, belly, 1.5, foot));
    let shapes = &mut stage.shapes;
    let lid = bevel(
        shapes,
        &footed,
        &|_| true,
        &[
            (&|p| (p.z - LID).abs() < 0.01 && side(p, 1.0), BevelSize::Equal(rim)),
            (&|p| p.z > LID + 8.9, BevelSize::Equal(1.0)),
        ],
    )?;
    let lid = moved(shapes, &lid, &Matrix { origin: Vec3::Z * (HIGH + LIFT), ..Matrix::IDENTITY })?;
    stage.show("Lid", Look::Green, lid)
}

/// The points that pull the two sides of the leaf. Halfway a side is 3/4 as far out as its two middle points.
fn pulls(size: f64, belly: f64, side: f64) -> [Vec3; 4] {
    let (x, y) = (LONG * size, belly * size * 4.0 / 3.0);
    [(-1.0, 0.0), (-0.35, 1.0), (0.35, 1.0), (1.0, 0.0)].map(|(a, b)| Vec3::new(-a * side * x, b * side * y, 0.0))
}

/// A leaf around the origin, counter-clockwise.
fn leaf(size: f64, belly: f64) -> Border {
    let side = |side: f64| {
        let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        let curve = Spline { degree: 3, knots, points: pulls(size, belly, side).to_vec(), weights: Vec::new() };
        Segment { curve: Curve::Spline(curve.into()), start: 0.0, end: 1.0 }
    };
    border([side(1.0), side(-1.0)])
}

/// What a bevel outside of a leaf holds, `wide` on the flat side and `high` on the wall. A leaf that grows by s wins its
/// border times s, and s² times half of the turn of its sides and the cotangent of half the angle at each point.
fn around(size: f64, belly: f64, wide: f64, high: f64) -> f64 {
    const STEPS: u32 = 400;
    let points = pulls(size, belly, 1.0);
    let speed = |t: f64| {
        let s = 1.0 - t;
        let ways = [points[1] - points[0], points[2] - points[1], points[3] - points[2]];
        ((ways[0] * (s * s) + ways[1] * (2.0 * s * t) + ways[2] * (t * t)) * 3.0).length()
    };
    // Simpson's rule
    let weight = |k: u32| if k == 0 || k == STEPS { 1.0 } else { f64::from(2 + 2 * (k % 2)) };
    let length: f64 =
        (0..=STEPS).map(|k| weight(k) * speed(f64::from(k) / f64::from(STEPS))).sum::<f64>() / f64::from(3 * STEPS);
    let start = points[1] - points[0];
    let angle = 2.0 * start.y.abs().atan2(start.x.abs());
    high * (2.0 * length * wide / 2.0 + (angle + 2.0 / (angle / 2.0).tan()) * wide * wide / 3.0)
}
