// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The drive of a record player: a rubber wheel touches the stepped motor shaft and the inside of the platter.

use crate::draw::{arc, at, block, border, circle, level, line, raise, rod, round_hole, rounded_rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    curve::{self, Segment},
    join,
    sketch::shapes::touch::{Demand, centres, circles},
    solid::sphere,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "turntable_drive",
    name: "Record player with idler wheel drive",
    about: "A rubber wheel carries the turning of a stepped motor shaft to the inside of the platter rim. It has to \
            touch both, whatever step it sits on: a circle with a given radius that touches two circles. The step sets \
            the speed of the record.",
    look_at: "Choose another speed: the wheel moves up or down to another step and swings to the place where it touches \
              again. The orange curve holds the centres of all wheels of any size that would touch both.",
    variants: &[
        "circles touching two or three curves, with a radius or a centre on a curve; all answers",
        "curves on which the centres of all touching circles lie",
    ],
    settings: &[
        Setting::choice("speed", "Turns in a minute", &["33 1/3", "45", "78"]),
        Setting::length("wheel", "Radius of the rubber wheel", 27.0, 20.0, 34.0),
        Setting::length("motor", "Motor from the middle", 62.0, 58.0, 70.0),
    ],
    build,
};

/// Inside radius of the platter rim, and turns of the motor in a minute.
const RIM: f64 = 110.0;
const MOTOR: f64 = 300.0;
/// The speeds and the height at which the step for each begins, and the thickness of a step and of the wheel.
const SPEEDS: [(f64, f64); 3] = [(100.0 / 3.0, 16.0), (45.0, 9.0), (78.0, 2.0)];
const STEP: f64 = 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let chosen = match values.choice("speed")? {
        "33 1/3" => 0,
        "45" => 1,
        _ => 2,
    };
    let (speed, height) = SPEEDS[chosen];
    let (radius, far) = (values.number("wheel")?, values.number("motor")?);
    let motor = at(-far * 0.5, -far * 0.75_f64.sqrt());

    stage.step("Plinth", "A wooden base, 290 x 260 mm, and the motor under it.");
    let outline = rounded_rectangle(at(-140.0, -132.0), at(170.0, 132.0), 16.0)?;
    let body = raise(&mut stage.shapes, &level(-22.0), &[outline], 18.0)?;
    stage.show("Plinth", Look::Wood, body)?;
    let body = rod(&mut stage.shapes, motor + Vec3::Z * -4.0, motor + Vec3::Z * 0.0, 36.0)?;
    stage.show("Motor", Look::Grey, body)?;

    stage.step("Stepped shaft", "One step for each speed: its radius is the speed times 110 mm over 300.");
    let mut steps = Vec::new();
    for (turns, low) in SPEEDS {
        let r = turns * RIM / MOTOR;
        steps.push(rod(&mut stage.shapes, motor + Vec3::Z * low, motor + Vec3::Z * (low + STEP), r)?);
    }
    steps.push(rod(&mut stage.shapes, motor, motor + Vec3::Z * 26.0, 5.0)?);
    let body = join(&stage.shapes, &steps.iter().collect::<Vec<_>>())?;
    stage.show("Motor shaft", Look::Brass, body)?;

    stage.step("Platter rim", "The ring that the wheel drives from inside, and the spindle in the middle.");
    let ring = [circle(Vec3::ZERO, RIM + 7.0), round_hole(Vec3::ZERO, RIM)];
    let body = raise(&mut stage.shapes, &level(0.0), &ring, 26.0)?;
    stage.show("Platter rim", Look::Aluminium, body)?;
    let body = rod(&mut stage.shapes, Vec3::Z * -4.0, Vec3::Z * 46.0, 4.0)?;
    stage.show("Spindle", Look::Steel, body)?;

    stage.step(
        "Rubber wheel",
        "A circle of the chosen radius that touches the step and the rim. Two places do that, one on each side of the \
         motor; the wheel takes the left one.",
    );
    let turns = speed * RIM / MOTOR;
    let rim = arc(Vec3::ZERO, RIM, 0.0, TAU);
    let step = arc(motor, turns, 0.0, TAU);
    let found = circles(&[Demand::Touches(&rim), Demand::Touches(&step), Demand::Radius(radius)])?;
    let inside: Vec<_> = found
        .iter()
        .filter(|w| (w.centre.length() + w.radius - RIM).abs() < 1e-6)
        .filter(|w| ((w.centre - motor).length() - w.radius - turns).abs() < 1e-6)
        .collect();
    let [one, two] = inside[..] else { return Err(Error::broken("not two places for the wheel")) };
    let (wheel, other) = if motor.cross(one.centre).z < 0.0 { (one, two) } else { (two, one) };
    stage.proof("Wheel from the middle of the platter", wheel.centre.length(), "mm", RIM - radius);
    stage.proof("Wheel from the motor shaft", (wheel.centre - motor).length(), "mm", turns + radius);
    stage.proof("Speed of the platter", MOTOR * turns / RIM, "", speed);
    stage.note("Circles of this radius that touch both", found.len() as f64, "");

    let low = height + 0.5;
    let tyre = [circle(wheel.centre, radius), round_hole(wheel.centre, radius - 6.0)];
    let body = raise(&mut stage.shapes, &level(low), &tyre, STEP - 1.0)?;
    stage.show("Tyre", Look::Black, body)?;
    let disc = [circle(wheel.centre, radius - 6.0), round_hole(wheel.centre, 3.0)];
    let body = raise(&mut stage.shapes, &level(low), &disc, STEP - 1.0)?;
    stage.show("Wheel", Look::Red, body)?;
    let body = rod(&mut stage.shapes, wheel.centre + Vec3::Z * -4.0, wheel.centre + Vec3::Z * 28.0, 3.0)?;
    stage.show("Wheel axle", Look::Steel, body)?;
    let spare = [circle(other.centre, radius), round_hole(other.centre, radius - 2.0)];
    let body = raise(&mut stage.shapes, &level(low), &spare, STEP - 1.0)?;
    stage.tool("The other place for the wheel", body)?;

    stage.step("Curve of the centres", "Wheels of every size that touch shaft and rim have their centres on one oval.");
    let ovals = centres(&Demand::Touches(&rim), &Demand::Touches(&step), RIM)?;
    let sum = |piece: &Segment| {
        let p = piece.curve.point(0.5 * (piece.start + piece.end));
        p.length() + (p - motor).length()
    };
    let oval = ovals.iter().find(|piece| (sum(piece) - RIM - turns).abs() < 1e-6);
    let mut oval = oval.ok_or_else(|| Error::broken("no oval of centres"))?.clone();
    if let curve::Curve::Circle { frame, .. } | curve::Curve::Ellipse { frame, .. } = &mut oval.curve {
        frame.origin.z = 36.0;
    }
    let body = wires(&mut stage.shapes, [&oval], 1.8)?;
    stage.mark("Curve of the centres", body)?;
    let body = sphere(&mut stage.shapes, wheel.centre + Vec3::Z * 36.0, 4.0)?;
    stage.mark("Centre of the wheel", body)?;

    stage.step("Platter and record", "Only the right half is put on, so that the drive stays open on the left.");
    let half = |inner: f64, outer: f64| -> Result<_> {
        let ends = [at(0.0, -outer), at(0.0, outer), at(0.0, inner), at(0.0, -inner)];
        Ok(border([
            arc(Vec3::ZERO, outer, -FRAC_PI_2, FRAC_PI_2),
            line(ends[1], ends[2])?,
            arc(Vec3::ZERO, inner, FRAC_PI_2, -FRAC_PI_2),
            line(ends[3], ends[0])?,
        ]))
    };
    let discs = [
        ("Platter", Look::Steel, 5.0, RIM + 7.0, 26.0, 4.0),
        ("Record", Look::Black, 36.0, RIM, 30.0, 2.0),
        ("Label", Look::Red, 5.0, 36.0, 30.0, 2.0),
    ];
    for (name, look, inner, outer, z, thick) in discs {
        let body = raise(&mut stage.shapes, &level(z), &[half(inner, outer)?], thick)?;
        stage.show(name, look, body)?;
    }

    stage.step("Arm", "The pick-up arm rests its head on the record.");
    let pivot = at(146.0, 96.0);
    let tip = at(78.0, -38.0);
    let post = rod(&mut stage.shapes, pivot + Vec3::Z * -4.0, pivot + Vec3::Z * 50.0, 11.0)?;
    stage.show("Arm post", Look::Steel, post)?;
    let tube = rod(&mut stage.shapes, pivot + Vec3::Z * 46.0, tip + Vec3::Z * 46.0, 3.0)?;
    stage.show("Arm", Look::Aluminium, tube)?;
    let body = block(&mut stage.shapes, tip + Vec3::new(-7.0, -14.0, 33.0), tip + Vec3::new(7.0, 1.0, 45.0))?;
    stage.show("Pick-up head", Look::Black, body)
}
