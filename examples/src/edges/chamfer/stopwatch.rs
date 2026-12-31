// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The case of an oval watch: every rim is an ellipse, and every ellipse has a wide polished bevel.

use super::bevel;
use crate::draw::{block, border, level, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut,
    edge::BevelSize,
    measure,
    sketch::Border,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "stopwatch",
    name: "Oval watch case",
    about: "The case of a pocket watch with an elliptical outline. Its outer rims and the rim of the window carry wide \
            bevels, which a polisher would make shine. A bevel along an ellipse is one smooth slope that follows the \
            curve all the way around.",
    look_at: "Look at the slope around the top and the one around the window: both follow their ellipse with the same \
              width everywhere. Make the outline rounder or slimmer, and change the angle of the top bevel.",
    variants: &[
        "along an ellipse or a spline",
        "same distance on both sides, straight edge",
        "distance and angle",
        "circle: rim of a pin or hole",
    ],
    settings: &[
        Setting::length("top", "Width of the top bevel, measured on the face", 2.5, 1.5, 3.0),
        Setting::angle("angle", "Angle of the top bevel", 40.0, 30.0, 50.0),
        Setting::length("window", "Bevel of the window", 1.5, 1.0, 2.0),
        Setting::length("width", "Half width of the case", 19.0, 17.0, 21.0),
    ],
    build,
};

/// Half length and height of the case, and how much narrower the window is than the case on each side.
const LONG: f64 = 23.0;
const HIGH: f64 = 11.0;
const RIM: f64 = 5.0;
/// Bevel of the bottom rim.
const BACK: f64 = 2.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (top, angle) = (values.number("top")?, values.angle("angle")?);
    let (window, short) = (values.number("window")?, values.number("width")?);
    let inner = [LONG - RIM, short - RIM];

    stage.step(
        "Blank",
        format!("An oval ring of {} x {} mm, {HIGH} mm high, with an oval window.", 2.0 * LONG, 2.0 * short),
    );
    let shapes = &mut stage.shapes;
    let outline = [oval(LONG, short, false), oval(inner[0], inner[1], true)];
    let blank = raise(shapes, &level(0.0), &outline, HIGH)?;
    stage.before("Blank with sharp rims", blank.clone())?;

    stage.step(
        "Bevel the rims",
        format!(
            "{top} mm on the top face at {:.0} degrees around the top, {BACK} mm around the back, and {window} mm around \
             the window.",
            angle.to_degrees()
        ),
    );
    let outer = |p: Vec3| (p.x.abs() > LONG - 1.0) || p.y.abs() > short - 1.0;
    let on_top = move |p: Vec3| (p.z - HIGH).abs() < 0.01 && outer(p);
    let below = move |p: Vec3| p.z.abs() < 0.01 && outer(p);
    let seat = move |p: Vec3| (p.z - HIGH).abs() < 0.01 && !outer(p);
    let flat = |centre: Vec3| centre.z < 0.01 || centre.z > HIGH - 0.01;
    let shapes = &mut stage.shapes;
    let before = measure(shapes, &blank)?.volume;
    let case = bevel(
        shapes,
        &blank,
        &flat,
        &[
            (&on_top, BevelSize::Angle { first: top, angle, flipped: false }),
            (&below, BevelSize::Equal(BACK)),
            (&seat, BevelSize::Equal(window)),
        ],
    )?;
    // A rim of length L around an upright wall loses b (L a / 2 -+ pi a^2 / 3): minus outside, plus at a hole.
    let lost = |length: f64, a: f64, b: f64, hole: f64| b * (length * a / 2.0 + hole * PI * a * a / 3.0);
    let around = perimeter(LONG, short);
    let expected = lost(around, top, top * angle.tan(), -1.0)
        + lost(around, BACK, BACK, -1.0)
        + lost(perimeter(inner[0], inner[1]), window, window, 1.0);
    stage.proof("Material that the bevels take", before - measure(&stage.shapes, &case)?.volume, "mm³", expected);
    stage.note("Length of the outer rim", around, "mm");
    stage.show("Case", Look::Steel, case)?;

    stage.step("Back, dial and hands", "A back lid, a white dial with its marks and two hands lie in the window.");
    let shapes = &mut stage.shapes;
    let back = raise(shapes, &level(0.0), &[oval(inner[0], inner[1], false)], 3.0)?;
    stage.show("Back lid", Look::Brass, back)?;
    let shapes = &mut stage.shapes;
    let dial = raise(shapes, &level(3.0), &[oval(inner[0], inner[1], false)], 2.0)?;
    stage.show("Dial", Look::White, dial)?;
    for hour in 0..12u32 {
        let way = TAU * f64::from(hour) / 12.0;
        let middle = Vec3::new(way.cos() * (inner[0] - 3.5), way.sin() * (inner[1] - 3.5), 5.0);
        let shapes = &mut stage.shapes;
        let long = if hour % 3 == 0 { 1.2 } else { 0.6 };
        let mark = block(shapes, middle - Vec3::new(long, long, 0.0), middle + Vec3::new(long, long, 1.0))?;
        stage.show(format!("Mark {hour}"), Look::Black, mark)?;
    }
    let shapes = &mut stage.shapes;
    let minute = block(shapes, Vec3::new(-0.6, 1.6, 5.0), Vec3::new(0.6, inner[1] - 5.5, 6.0))?;
    stage.show("Minute hand", Look::Black, minute)?;
    let shapes = &mut stage.shapes;
    let hours = block(shapes, Vec3::new(1.6, -0.8, 5.0), Vec3::new(inner[0] - 8.0, 0.8, 6.0))?;
    stage.show("Hour hand", Look::Black, hours)?;
    let shapes = &mut stage.shapes;
    let pin = rod(shapes, Vec3::new(0.0, 0.0, 5.0), Vec3::new(0.0, 0.0, 7.0), 1.6)?;
    let pin = rims(shapes, &pin, &|p| p.z > 6.9, 0.5)?;
    stage.show("Pin of the hands", Look::Red, pin)?;

    stage
        .step("Crown and lugs", "A winding crown at the side and two pairs of lugs for the strap, with bevelled ends.");
    let shapes = &mut stage.shapes;
    let core = raise(shapes, &level(-2.0), &[oval(LONG, short, false)], HIGH + 4.0)?;
    let crown = rod(shapes, Vec3::new(LONG - 1.0, 0.0, 5.5), Vec3::new(LONG + 4.5, 0.0, 5.5), 3.2)?;
    let crown = rims(shapes, &crown, &|p| p.x > LONG + 4.0, 1.0)?;
    let crown = cut(shapes, &crown, &[&core])?;
    stage.show("Crown", Look::Brass, crown)?;
    for (name, x, y) in [("Lug 1", -9.0, 1.0), ("Lug 2", 5.0, 1.0), ("Lug 3", -9.0, -1.0), ("Lug 4", 5.0, -1.0)] {
        let shapes = &mut stage.shapes;
        let reach: f64 = short + 8.0;
        let (near, far) = (8.0 * y, reach * y);
        let lug = block(shapes, Vec3::new(x, near.min(far), 3.0), Vec3::new(x + 4.0, near.max(far), 8.0))?;
        // The two long edges at the far end are bevelled, so that the lug does not catch on the sleeve.
        let tip = move |p: Vec3| (p.y.abs() - reach).abs() < 0.01 && (p.x - x - 2.0).abs() < 0.1;
        let lug = rims(shapes, &lug, &tip, 2.0)?;
        let lug = cut(shapes, &lug, &[&core])?;
        stage.show(name, Look::Steel, lug)?;
    }
    Ok(())
}

/// An oval around the z axis, counter-clockwise, or clockwise as a hole.
fn oval(major: f64, minor: f64, hole: bool) -> Border {
    let curve = Curve::Ellipse { frame: Frame::WORLD, major, minor };
    let (start, end) = if hole { (TAU, 0.0) } else { (0.0, TAU) };
    border([Segment { curve, start, end }])
}

/// The length of an ellipse; the sum over equal steps of the angle converges very fast.
fn perimeter(major: f64, minor: f64) -> f64 {
    let step = TAU / 720.0;
    (0..720).map(|i| (major * (f64::from(i) * step).sin()).hypot(minor * (f64::from(i) * step).cos()) * step).sum()
}

fn rims(shapes: &mut Shapes, body: &Body, choose: &dyn Fn(Vec3) -> bool, size: f64) -> Result<Body> {
    bevel(shapes, body, &|_| true, &[(choose, BevelSize::Equal(size))])
}
