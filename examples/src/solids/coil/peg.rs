// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A clothes peg: two wooden halves and a torsion spring whose legs lie in their grooves.

use crate::draw::{at, block, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, cut, measure, moved,
    spring::{Hook, Spring, tension},
    turn,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "peg",
    name: "Clothes peg",
    about: "A torsion spring holds the two halves of the peg. Its coil lies in a notch at the joint, cut open here at \
            the front, and its two legs lie in shallow grooves on the outer faces of the handles. When the handles are \
            pressed together, the legs go with them and the coil is wound further.",
    look_at: "Press the peg: the jaws open around the washing line, and the legs of the spring turn with their halves. \
              Change the turns and the wire.",
    variants: &["tension spring with hooks, torsion spring with legs"],
    settings: &[
        Setting::angle("press", "Each half pressed by", 3.0, 0.0, 5.0),
        Setting::count("turns", "Whole turns of the spring", 4, 3, 6),
        Setting::length("wire", "Thickness of the wire", 1.0, 0.8, 1.2),
    ],
    build,
};

/// The diameter of the coil, the air between its turns, and the length of a leg.
const COIL: f64 = 12.0;
const GAP: f64 = 0.05;
const LEG: f64 = 24.0;
/// Half the width of the peg, and where the washing line lies and how thick it is.
const WIDE: f64 = 8.0;
const LINE_AT: f64 = 30.0;
const LINE: f64 = 2.2;

/// One half, the upper one for `up` = 1: flat jaw to the right, handle to the left. The coil lies in a notch of its
/// own width that is open to the front, one leg in a shallow groove on the outer face at `y`.
fn half(shapes: &mut Shapes, up: f64, y: f64, long: f64, wire: f64) -> Result<Body> {
    let top = COIL / 2.0;
    let outline =
        [(-38.0, 4.4), (-4.0, 0.9), (0.0, 0.4), (44.0, 0.4), (45.0, 1.6), (44.0, 2.8), (24.0, top), (-38.0, top)];
    let mut corners: Vec<Vec3> = outline.iter().map(|(x, z)| at(*x, z * up)).collect();
    // The lower half is the mirror image, so its corners go the other way round.
    if up < 0.0 {
        corners.reverse();
    }
    let front = Frame { origin: Vec3::Y * WIDE, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let body = raise(shapes, &front, &[polygon(&corners)?], 2.0 * WIDE)?;
    let (open, back) = (Vec3::Y * (-WIDE - 1.0), Vec3::Y * (long / 2.0 + wire));
    let notch = rod(shapes, open, back, top + wire / 2.0 + 0.5)?;
    let end = |y: f64| Vec3::new(LINE_AT, y, 0.0);
    let line = rod(shapes, end(-WIDE - 1.0), end(WIDE + 1.0), LINE + 0.1)?;
    let (near, far) = (up * (top - wire / 2.0 - 0.05), up * (top + 2.0));
    let half_wide = wire / 2.0 + 0.15;
    let low = Vec3::new(-LEG - 1.0, y - half_wide, near.min(far));
    let groove = block(shapes, low, Vec3::new(0.5, y + half_wide, near.max(far)))?;
    cut(shapes, &body, &[&notch, &line, &groove])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let press = values.angle("press")?;
    let wire = values.number("wire")?;
    let whole = f64::from(values.count("turns")?);
    // Half a turn more brings the second leg back beside the first, and pressing winds it further by twice the angle.
    let turns = whole + 0.5 + press / PI;
    let pitch = super::close_pitch(COIL / 2.0, wire + GAP);
    let long = pitch * turns;
    let across = Axis { origin: Vec3::ZERO, direction: Vec3::Y };

    stage.step("Spring", format!("{turns:.2} turns of {wire} mm wire around the joint, with two legs of {LEG} mm."));
    // The first turn begins on top, where the upper leg leaves it towards the handles.
    let axis = Frame { origin: Vec3::Y * (-long / 2.0), x: Vec3::Z, y: Vec3::X, z: Vec3::Y };
    let spring = Spring { axis, wire, diameter: COIL, left: false };
    let body = tension(&mut stage.shapes, &spring, turns, GAP, [Hook::Leg(LEG); 2])?;
    let found = measure(&stage.shapes, &body)?.volume;
    let length = turns * (PI * COIL).hypot(pitch) + 2.0 * LEG;
    stage.proof("Volume of the wire", found, "mm³", PI * wire * wire / 4.0 * length);
    stage.note("Wound further by pressing", (2.0 * press / TAU) * 360.0, "deg");
    let body = moved(&mut stage.shapes, &body, &turn(&across, -press)?)?;
    stage.show("Spring", Look::Steel, body)?;

    stage.step("Two halves", "Flat wooden halves with a notch for the coil, a groove for a leg and one for the line.");
    // A leg leaves the coil at its end, moved along the axis by half the length of the coil.
    let upper = half(&mut stage.shapes, 1.0, -long / 2.0, long, wire)?;
    let lower = half(&mut stage.shapes, -1.0, long / 2.0, long, wire)?;
    let upper = moved(&mut stage.shapes, &upper, &turn(&across, -press)?)?;
    let lower = moved(&mut stage.shapes, &lower, &turn(&across, press)?)?;
    stage.show("Upper half", Look::Wood, upper)?;
    stage.show("Lower half", Look::Wood, lower)?;

    stage.step("Washing line", "A line between the jaws, and the edge of a cloth that hangs over it.");
    let from = Vec3::new(LINE_AT, -30.0, 0.0);
    let line = rod(&mut stage.shapes, from, from + Vec3::Y * 60.0, LINE)?;
    stage.show("Washing line", Look::White, line)?;
    let low = Vec3::new(LINE_AT - LINE - 1.2, -26.0, -34.0);
    let cloth = block(&mut stage.shapes, low, Vec3::new(LINE_AT - LINE - 0.2, -WIDE - 0.5, 0.0))?;
    stage.show("Cloth", Look::Blue, cloth)
}
