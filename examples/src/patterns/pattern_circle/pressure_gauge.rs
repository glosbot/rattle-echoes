// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pressure gauge: every mark of the scale is one mark, turned around the needle's axle over a part of a turn.

use crate::draw::{arc, at, border, line, polygon, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, join, measure, moved,
    pattern::{circle, copies, without},
    solid::{Revolve, revolve},
    turn,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pressure_gauge",
    name: "Pressure gauge",
    about: "A dial with a needle. The large marks are one mark at the top, repeated to both sides of it: the pattern \
            is symmetric. The small marks and the red field start at one end of the scale and run to one side, so their \
            angle has a sign. The screws of the rim go all the way round.",
    look_at: "The yellow marks are the ones that are drawn. Widen the scale and see the large marks open to both sides \
              alike. Change the number of small steps, and move the needle.",
    variants: &[
        "full turn, part of a turn, symmetric",
        "part of a turn, symmetric",
        "part of a turn, one side",
        "full turn",
    ],
    settings: &[
        Setting::angle("sweep", "Angle of the whole scale", 260.0, 180.0, 300.0),
        Setting::count("each", "Large marks on each side of the middle one", 4, 2, 5),
        Setting::count("fine", "Small steps between two large marks", 5, 2, 8),
        Setting::length("reading", "Reading of the needle (0 to 100)", 62.0, 0.0, 100.0),
    ],
    build,
};

const AXLE: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
/// Where the front of the dial lies; all marks stand on it.
const FACE: f64 = 4.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let sweep = values.angle("sweep")?;
    let (each, fine) = (values.count("each")?, values.count("fine")?);
    let reading = values.number("reading")?;

    stage.step("Case", "A cup turned from its outline, a white dial in it and a threaded socket below.");
    case(stage)?;

    stage.step("The mark at the top", "A black bar at twelve o'clock, the middle of the scale.");
    let large = bar(&mut stage.shapes, 5.5, 82.0, 105.0, 1.6)?;
    stage.show("The large mark that is drawn", Look::Yellow, large.clone())?;

    let majors = 2 * each + 1;
    stage.step(
        "Large marks",
        format!("{majors} of them over {:.0} degrees, half on each side of the one that is drawn.", sweep.to_degrees()),
    );
    let places = circle(&AXLE, majors, sweep, true)?;
    let made = copies(&mut stage.shapes, &large, &places[1..])?;
    let made = together(&made)?;
    let one = measure(&stage.shapes, &large)?.volume;
    stage.proof(
        "Volume of the large copies",
        measure(&stage.shapes, &made)?.volume,
        "mm³",
        f64::from(majors - 1) * one,
    );
    stage.show("Large marks", Look::Black, made)?;

    stage.step(
        "Small marks",
        format!("From the start of the scale to one side: {fine} steps between two large ones, leaving those out."),
    );
    let steps = 2 * each * fine;
    let step = sweep / f64::from(steps);
    let first = turn(&AXLE, step - sweep / 2.0)?;
    let small = bar(&mut stage.shapes, 1.8, 95.0, 105.0, 1.2)?;
    let small = moved(&mut stage.shapes, &small, &first)?;
    let places = circle(&AXLE, steps - 1, sweep - 2.0 * step, false)?;
    // Where a large mark stands, no small one does.
    let out: Vec<usize> = (0..places.len()).filter(|k| (*k as u32 + 1).is_multiple_of(fine)).collect();
    let places = without(&places, &out)?;
    let made = copies(&mut stage.shapes, &small, &places[1..])?;
    // Where the last one has arrived, read from its own middle.
    let last = measure(&stage.shapes, made.last().unwrap_or(&small))?.centre;
    let found = last.x.atan2(last.z).to_degrees();
    stage.proof("Angle of the last small mark from the top", found, "deg", (sweep / 2.0 - step).to_degrees());
    let made = together(&made)?;
    stage.show("The small mark that is drawn", Look::Yellow, small)?;
    stage.show("Small marks", Look::Black, made)?;

    stage
        .step("Red field", "Six short pieces of a ring from the end of the scale backwards, so the angle is negative.");
    let piece = sweep * 0.3 / 6.0;
    let end = FRAC_PI_2 - sweep / 2.0;
    let ring = border([
        arc(Vec3::ZERO, 79.0, end, end + piece * 0.8),
        line(polar(79.0, end + piece * 0.8), polar(68.0, end + piece * 0.8))?,
        arc(Vec3::ZERO, 68.0, end, end + piece * 0.8).reversed(),
        line(polar(68.0, end), polar(79.0, end))?,
    ]);
    let zone = raise(&mut stage.shapes, &upright(FACE), &[ring], 1.0)?;
    let places = circle(&AXLE, 6, -piece * 5.0, false)?;
    let zone = copies(&mut stage.shapes, &zone, &places)?;
    stage.show("Red field", Look::Red, together(&zone)?)?;

    stage.step("Needle", "A pointed hand on its axle, turned to the reading.");
    let needle =
        polygon(&[at(-4.0, -20.0), at(4.0, -20.0), at(3.0, 20.0), at(0.4, 94.0), at(-0.4, 94.0), at(-3.0, 20.0)])?;
    let needle = raise(&mut stage.shapes, &upright(1.0), &[needle], 1.5)?;
    let boss = rod(&mut stage.shapes, Vec3::Y * -5.0, Vec3::Y * FACE, 9.0)?;
    let needle = join(&stage.shapes, &[&needle, &boss])?;
    let angle = sweep * (reading / 100.0 - 0.5);
    let needle = moved(&mut stage.shapes, &needle, &turn(&AXLE, angle)?)?;
    stage.show("Needle", Look::Blue, needle)?;
    stage.note("Reading", reading, "");

    stage.step("Screws of the rim", "One slotted screw head, repeated all the way round.");
    screws(stage)
}

fn polar(radius: f64, angle: f64) -> Vec3 {
    at(radius * angle.cos(), radius * angle.sin())
}

/// The plane of the dial, `back` millimetres behind the face of the needle. Bodies pushed up from it come forward.
fn upright(back: f64) -> Frame {
    Frame { origin: Vec3::Y * back, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

/// A flat mark at the top of the dial, standing out from it.
fn bar(shapes: &mut Shapes, width: f64, from: f64, to: f64, high: f64) -> Result<Body> {
    let outline = polygon(&[at(-width / 2.0, from), at(width / 2.0, from), at(width / 2.0, to), at(-width / 2.0, to)])?;
    raise(shapes, &upright(FACE), &[outline], high)
}

fn case(stage: &mut Stage) -> Result<()> {
    let turned = |shapes: &mut Shapes, corners: &[Vec3]| {
        let borders = [polygon(corners)?];
        let turning = Revolve { place: Frame::WORLD, borders: &borders, axis: AXLE, start: 0.0, end: TAU, solid: true };
        revolve(shapes, &turning)
    };
    let cup = [
        at(0.0, 8.0),
        at(113.0, 8.0),
        at(113.0, -12.0),
        at(128.0, -12.0),
        at(132.0, -8.0),
        at(132.0, 26.0),
        at(124.0, 34.0),
        at(0.0, 34.0),
    ];
    let cup = turned(&mut stage.shapes, &cup)?;
    stage.show("Case", Look::Steel, cup)?;
    let dial = turned(&mut stage.shapes, &[at(0.0, FACE), at(112.8, FACE), at(112.8, 8.0), at(0.0, 8.0)])?;
    stage.show("Dial", Look::White, dial)?;
    let stem = rod(&mut stage.shapes, Vec3::new(0.0, 14.0, -128.0), Vec3::new(0.0, 14.0, -176.0), 16.0)?;
    let corners: Vec<Vec3> = (0..6).map(|k| polar(25.0, f64::from(k) * TAU / 6.0) + Vec3::Y * 14.0).collect();
    let flat = Frame { origin: Vec3::Z * -154.0, ..Frame::WORLD };
    let nut = raise(&mut stage.shapes, &flat, &[polygon(&corners)?], 16.0)?;
    let socket = join(&stage.shapes, &[&stem, &nut])?;
    stage.show("Socket", Look::Brass, socket)
}

fn screws(stage: &mut Stage) -> Result<()> {
    let at_rim = Vec3::Z * 120.5;
    let head = rod(&mut stage.shapes, at_rim - Vec3::Y * 15.0, at_rim - Vec3::Y * 12.0, 5.0)?;
    let slot = crate::draw::block(
        &mut stage.shapes,
        at_rim + Vec3::new(-6.0, -16.0, -1.0),
        at_rim + Vec3::new(6.0, -13.5, 1.0),
    )?;
    let head = echoes_kernel::cut(&stage.shapes, &head, &[&slot])?;
    let places = circle(&AXLE, 6, TAU, false)?;
    let all = copies(&mut stage.shapes, &head, &places)?;
    stage.show("Screws", Look::Black, together(&all)?)
}
