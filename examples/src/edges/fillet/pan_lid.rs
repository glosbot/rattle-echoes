// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The lid of a small pot: its top is a cone so flat that one hardly sees it, and both roundings lie beside that cone.

use super::{round, same};
use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    solid::{End, cone},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pan_lid",
    name: "Pot lid with a flat cone",
    about: "The lid of a small pot. Its top rises by a few degrees only, so that water runs off and the metal stays stiff. The \
            rim and the foot of the handle boss are rounded, both against this almost flat cone. The rim loses material, \
            the foot of the boss gets some.",
    look_at: "Look at the lid from the side: the top is a cone. Look at the foot of the boss, where the hollow rounding \
              goes around, and at the rim. The sharp lid beside it shows the difference.",
    variants: &["beside an almost flat cone, or a face that turns or bends away along the edge"],
    settings: &[
        Setting::angle("slope", "Slope of the top", 2.0, 1.0, 4.0),
        Setting::length("rim", "Radius at the rim", 4.0, 2.0, 5.0),
        Setting::length("foot", "Radius at the foot of the boss", 4.0, 2.0, 6.0),
    ],
    build,
};

/// The radius of the lid, the height of its edge, and the radius of the handle boss.
const LID: f64 = 42.0;
const EDGE: f64 = 6.0;
const BOSS: f64 = 11.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (slope, rim, foot) = (values.angle("slope")?, values.number("rim")?, values.number("foot")?);
    let height = |radius: f64| EDGE + (LID - radius) * slope.tan();

    stage
        .step("Sharp lid", "A disc with a cone on it, a ring below that sits in the pot, and the boss for the handle.");
    let shapes = &mut stage.shapes;
    let disc = rod(shapes, Vec3::ZERO, Vec3::Z * EDGE, LID)?;
    let low = End { centre: Vec3::Z * EDGE, radius: LID };
    let top = cone(shapes, low, End { centre: Vec3::Z * height(6.0), radius: 6.0 })?;
    let ring = rod(shapes, Vec3::Z * -5.0, Vec3::Z, 37.0)?;
    let inside = rod(shapes, Vec3::Z * -6.0, Vec3::Z * 0.5, 34.0)?;
    let ring = cut(shapes, &ring, &[&inside])?;
    let neck = height(0.0) + 8.0;
    let boss = rod(shapes, Vec3::Z * 3.0, Vec3::Z * neck, BOSS)?;
    let sharp = join(shapes, &[&disc, &top, &boss])?;
    let knob = handle(shapes, neck)?;
    let unrounded = join(shapes, &[&sharp, &ring, &knob])?;
    stage.before("Lid with sharp edges", unrounded.clone())?;

    stage.step(
        "Rim and foot of the boss",
        format!("{rim} mm between the upright edge and the cone, and a hollow {foot} mm where the boss stands on it."),
    );
    let edge = |p: Vec3| same(p.z, EDGE) && same(p.x.hypot(p.y), LID);
    let around = |p: Vec3| same(p.z, height(BOSS)) && same(p.x.hypot(p.y), BOSS);
    let rounded = round(&mut stage.shapes, &sharp, &[(&edge, rim), (&around, foot)])?;
    let more = measure(&stage.shapes, &rounded)?.volume - measure(&stage.shapes, &sharp)?.volume;
    let by_hand = ring_of(foot, slope, BOSS, 1.0) - ring_of(rim, slope, LID, -1.0);
    stage.proof("Material that the boss gets, less what the rim loses", more, "mm³", by_hand);

    stage.step("Handle", "A knob with round rims on the boss.");
    let lid = join(&stage.shapes, &[&rounded, &ring, &knob])?;
    stage.show("Lid", Look::Aluminium, lid)?;

    stage.step("Sharp one beside it", "The same lid with its sharp edges, to compare.");
    let away = Matrix { origin: Vec3::new(100.0, 0.0, 0.0), ..Matrix::IDENTITY };
    let twin = moved(&mut stage.shapes, &unrounded, &away)?;
    stage.show("Lid with sharp edges, beside it", Look::Grey, twin)
}

/// The knob of the handle, with both of its rims round.
fn handle(shapes: &mut Shapes, from: f64) -> Result<Body> {
    let stem = rod(shapes, Vec3::Z * (from - 1.0), Vec3::Z * (from + 7.0), 6.0)?;
    let cap = rod(shapes, Vec3::Z * (from + 6.0), Vec3::Z * (from + 16.0), 14.0)?;
    let rims = |p: Vec3| same(p.z, from + 6.0) || same(p.z, from + 16.0);
    let cap = round(shapes, &cap, &[(&rims, 4.0)])?;
    join(shapes, &[&stem, &cap])
}

/// What a ball takes from, or adds to, the corner between an upright cylinder of this radius and the cone: the area of
/// the piece times the way of its middle. `out` is -1 for the rim, whose corner lies inwards, and 1 for the boss.
fn ring_of(ball: f64, slope: f64, radius: f64, out: f64) -> f64 {
    let open = PI / 2.0 + slope;
    let half = open / 2.0;
    let bend = PI - open;
    let (kites, fan) = (ball * ball / half.tan(), ball * ball * bend / 2.0);
    let far = ball / half.sin();
    let middle = (kites * (ball / half.tan() * half.cos() + far) / 3.0)
        - fan * (far - 4.0 * ball * (bend / 2.0).sin() / (3.0 * bend));
    // How far the line that halves the corner goes away from the axis, for each mm of it.
    let away = out * slope.cos() / (2.0 * half.cos());
    TAU * (radius * (kites - fan) + away * middle)
}
