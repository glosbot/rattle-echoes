// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The lid of a box with a grip that hangs over its rim: one chain of edges that turns from an inner to an outer one.

use super::{corner, round, same};
use crate::draw::{at, level, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Matrix, Result, Vec3, join, measure, moved};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "tab_lid",
    name: "Lid with a finger grip",
    about: "The lid of a box, with a grip that reaches over its rim so that a finger can lift it. The edge around the grip \
            is an inner one on the lid and down its side. Below the rim it becomes an outer one, because there is \
            nothing under the grip but air. One rounding goes along the whole chain.",
    look_at: "Follow the hollow edge over the rim of the lid and down its side: at the lower end of the grip it turns into \
              a round one. Turn the lid and look at the grip from below. The lid without this rounding stands behind it.",
    variants: &[
        "chain that is outer in one part and inner in another",
        "chain of edges that go on into each other",
        "straight edge, inner (adds material)",
    ],
    settings: &[
        Setting::length("foot", "Radius around the grip", 2.0, 0.5, 3.0),
        Setting::length("rim", "Radius at the rim of the lid", 4.0, 1.0, 6.0),
        Setting::length("reach", "How far the grip hangs over", 12.0, 10.0, 18.0),
    ],
    build,
};

/// Half the length and depth of the lid, how thick it is, and the radius of its corners.
const LID: Vec3 = Vec3::new(50.0, 35.0, 12.0);
const CORNER: f64 = 12.0;
/// The grip: half its width, its lower and its upper side, where it ends on the lid, and the radius of its corners.
const HALF: f64 = 15.0;
const LOW: f64 = 5.0;
const HIGH: f64 = 18.0;
const BACK: f64 = -12.0;
const TURN: f64 = 7.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (foot, rim, reach) = (values.number("foot")?, values.number("rim")?, values.number("reach")?);

    stage.step("Lid", format!("100 x 70 x 12 mm, with a rim of {rim} mm all around."));
    let shapes = &mut stage.shapes;
    let outline = rounded_rectangle(at(-LID.x, -LID.y), at(LID.x, LID.y), CORNER)?;
    let lid = raise(shapes, &level(0.0), &[outline], LID.z)?;
    let lid = round(shapes, &lid, &[(&|p| same(p.z, LID.z), rim)])?;

    stage.step(
        "Grip",
        format!("It stands on the lid and hangs {reach} mm over its front. Its upper rim is rounded with 3 mm."),
    );
    let shapes = &mut stage.shapes;
    let outline = rounded_rectangle(at(-HALF, -LID.y - reach), at(HALF, BACK), TURN)?;
    let grip = raise(shapes, &level(LOW), &[outline], HIGH - LOW)?;
    let grip = round(shapes, &grip, &[(&|p| same(p.z, HIGH), 3.0)])?;
    let sharp = join(shapes, &[&lid, &grip])?;

    stage.step(
        "Around the grip",
        format!(
            "One chain with {foot} mm: across the lid, over its rim, down its side, and on around the grip from below."
        ),
    );
    let inner = |p: Vec3| p.z <= LID.z && p.z > LOW && p.x.abs() < HALF + 0.1 && p.y > -LID.y - 0.1 && p.y < BACK + 0.1;
    let outer = |p: Vec3| same(p.z, LOW) && p.y < -LID.y - 0.1;
    let body = round(&mut stage.shapes, &sharp, &[(&|p| inner(p) || outer(p), foot)])?;
    // By hand: each part of the way has the same cross-section, and in a bend the way of its middle counts.
    let (area, middle) = corner(foot);
    let on_lid = 2.0 * (LID.y + BACK - TURN - rim) + 2.0 * (HALF - TURN) + 2.0 * FRAC_PI_2 * (TURN + middle);
    let on_rim = 2.0 * (FRAC_PI_2 * (rim + middle) + LID.z - rim - LOW);
    let below = 2.0 * (reach - TURN) + 2.0 * (HALF - TURN) + TAU / 2.0 * (TURN - middle);
    let more = measure(&stage.shapes, &body)?.volume - measure(&stage.shapes, &sharp)?.volume;
    stage.proof(
        "Material added at the inner part less that taken at the outer",
        more,
        "mm³",
        area * (on_lid + on_rim - below),
    );
    stage.show("Lid", Look::Green, body)?;

    stage.step("Sharp one behind it", "The lid before the last rounding, to compare.");
    let away = Matrix { origin: Vec3::new(45.0, 90.0, 0.0), ..Matrix::IDENTITY };
    let twin = moved(&mut stage.shapes, &sharp, &away)?;
    stage.show("Lid with a sharp edge around the grip", Look::Grey, twin)
}
