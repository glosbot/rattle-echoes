// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A hinge: two sheet leaves with a rolled hem each, notched into knuckles around one pin.

use crate::draw::{at, block, rectangle, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::sheet_metal::{Hem, HemPlace, Position, Rule, Sheet};
use echoes_kernel::{Axis, Body, Frame, Result, Vec3, examine, moved, turn};

pub(super) const EXAMPLE: Example = Example {
    key: "hinge",
    name: "Door hinge",
    about: "A hinge of two leaves of sheet metal. A rolled hem curls one edge of each leaf into a tube, and notches cut the tube into \
            knuckles. The knuckles of the two leaves interlock, and a steel pin holds them \
            together.",
    look_at: "The pin is drawn a little way out. Pull it further, open the hinge, and change how many knuckles it has and how \
              far each one is rolled. The first leaf as it is punched lies behind.",
    variants: &["flat, open, rolled, teardrop, rope, double"],
    settings: &[
        Setting::count("knuckles", "Knuckles", 5, 3, 7),
        Setting::angle("roll", "How far a knuckle is rolled", 285.0, 240.0, 295.0),
        Setting::angle("open", "How far the hinge is open", 35.0, 0.0, 110.0),
        Setting::length("pull", "How far the pin is pulled out", 16.0, 0.0, 50.0),
        Setting::length("thickness", "Thickness of the sheet", 2.0, 1.0, 2.0),
    ],
    build,
};

/// Length of the hinge along its pin, and width of a leaf.
const LENGTH: f64 = 80.0;
const WIDE: f64 = 30.0;
/// Inner radius of a knuckle.
const RADIUS: f64 = 2.4;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, t) = (values.count("knuckles")?, values.number("thickness")?);
    let (roll, open) = (values.angle("roll")?, values.angle("open")?);
    let rule = Rule::new(t);

    stage.step("Leaves", "Two flat leaves of 30 x 80 mm with three screw holes each.");
    let first = leaf(&rule, -1.0)?;
    let second = leaf(&rule, 1.0)?;

    stage.step("Knuckles", "One rolled hem along the inner edge of each leaf, with an inner radius of 2.4 mm.");
    let place = HemPlace { position: Position::Adjacent, ..HemPlace::default() };
    let hem = Hem::Rolled { radius: RADIUS, angle: roll };
    let mut leaves = Vec::new();
    for sheet in [first, second] {
        let edge = sheet.edge_near(Vec3::new(0.0, LENGTH / 2.0, t / 2.0))?;
        leaves.push(sheet.hem(&edge, &hem, &place)?);
    }

    stage.step(
        "Notches",
        "Every other piece is cut out of the roll, the other ones in each leaf, so that they interlock.",
    );
    let one = notched(stage, &leaves[0], count, 0, -1.0)?;
    let other = notched(stage, &leaves[1], count, 1, 1.0)?;
    let pattern = one.1.flat_body(&mut stage.shapes)?;
    let aside = echoes_kernel::Matrix { origin: Vec3::new(-WIDE - 24.0, 0.0, 0.0), ..echoes_kernel::Matrix::IDENTITY };
    let pattern = moved(&mut stage.shapes, &pattern, &aside)?;
    stage.show("First leaf, flat", Look::Grey, pattern)?;
    stage.show("First leaf", Look::Steel, one.0)?;
    let other = other.0;

    stage.step("Open", "The second leaf is turned around the axis of the pin.");
    let axis = Axis { origin: Vec3::new(0.0, 0.0, t + RADIUS), direction: -Vec3::Y };
    let matrix = turn(&axis, open)?;
    let other = moved(&mut stage.shapes, &other, &matrix)?;
    stage.show("Second leaf", Look::Aluminium, other)?;

    stage.step("Pin", "A pin with a head, 0.2 mm smaller than the knuckles, pushed in from one end.");
    let pull = values.number("pull")?;
    let point = |y: f64| Vec3::new(0.0, y, t + RADIUS);
    let shaft = rod(&mut stage.shapes, point(-2.0 - pull), point(LENGTH + 2.0 - pull), RADIUS - 0.2)?;
    let head = rod(&mut stage.shapes, point(-4.5 - pull), point(-2.0 - pull), RADIUS + 1.6)?;
    let pin = echoes_kernel::join(&stage.shapes, &[&shaft, &head])?;
    stage.show("Pin", Look::Brass, pin)?;

    stage.step("Door and frame", "A strip of wood under the first leaf shows where the hinge is screwed on.");
    let frame =
        block(&mut stage.shapes, Vec3::new(-WIDE - 6.0, -6.0, -10.0), Vec3::new(-RADIUS - t - 1.0, LENGTH + 6.0, 0.0))?;
    stage.show("Frame", Look::Wood, frame)
}

/// A leaf to one side of the axis, `side` -1 or 1, that reaches to the axis before it is rolled.
fn leaf(rule: &Rule, side: f64) -> Result<Sheet> {
    let mut borders = vec![rectangle(at(f64::min(side * WIDE, 0.0), 0.0), at(f64::max(side * WIDE, 0.0), LENGTH))?];
    for y in [14.0, 40.0, 66.0] {
        borders.push(round_hole(at(side * (WIDE - 9.0), y), 3.0));
    }
    Sheet::flat(rule, &Frame::WORLD, &borders)
}

/// The leaf without every other knuckle, its body, and a proof of its volume.
fn notched(stage: &mut Stage, rolled: &Sheet, count: u32, own: u32, side: f64) -> Result<(Body, Sheet)> {
    let t = rolled.rule().thickness;
    let root = RADIUS + t + 0.7;
    let (wide, gap) = (LENGTH / f64::from(count), 0.25);
    let (mut notches, mut kept) = (Vec::new(), 0.0);
    for i in 0..count {
        let (low, high) = (wide * f64::from(i), wide * f64::from(i + 1));
        if i % 2 == own {
            // A knuckle stays, a gap away from the notches beside it
            kept += high - low - if i > 0 { gap } else { 0.0 } - if i + 1 < count { gap } else { 0.0 };
            continue;
        }
        let low = if i == 0 { -1.0 } else { low - gap };
        let high = if i + 1 == count { LENGTH + 1.0 } else { high + gap };
        let (near, far) = (side * root, side * -30.0);
        notches.push(rectangle(at(near.min(far), low), at(near.max(far), high))?);
    }
    let sheet = rolled.cut(&notches)?;
    let body = sheet.body(&mut stage.shapes)?;

    // A knuckle is the ring sector of its bend; the flat strip of the bend becomes that
    let folded = volume(stage, &body)?;
    let flat = sheet.flat_body(&mut stage.shapes)?;
    let angle = sheet.bends()[0].angle.abs();
    let ring = angle / 2.0 * ((RADIUS + t).powi(2) - RADIUS * RADIUS);
    let strip = angle * (RADIUS + 0.44 * t) * t;
    let expected = volume(stage, &flat)? + kept * (ring - strip);
    stage.proof(format!("Volume of leaf {}", own + 1), folded, "mm³", expected);
    Ok((body, sheet))
}

fn volume(stage: &Stage, body: &Body) -> Result<f64> {
    Ok(examine(&stage.shapes, body)?.1?.volume)
}
