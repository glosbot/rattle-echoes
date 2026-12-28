// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An alpine horn: a ring that grows along a bent path, and a bell for which a second curve says how wide it gets.

use crate::draw::{at, block, circle, line, polygon, raise, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    cut, join, measure, moved,
    solid::{End, Fit, Stand, Sweep, Ways, cone, sweep, sweep_by},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "horn",
    name: "Model of an alpine horn",
    about: "The long wooden horn of the mountains, as a model. A thin ring is carried along the bent body and grows \
            evenly on its way. The bell is the same ring carried along a short straight line, with a second curve beside \
            it that says how large the ring has to be at each place.",
    look_at: "The yellow copy in front is cut open: the hole goes through from the mouthpiece into the bell. Choose \
              what the guide of the bell does to the ring: grow it, or only stretch it towards itself.",
    variants: &[
        "circle along a line, an arc or a spline",
        "outline that grows on its way",
        "guided by a second curve, stretching or not",
        "outline with holes",
    ],
    settings: &[
        Setting::choice("fit", "What the guide does to the ring", &["grows it", "stretches it"]),
        Setting::length("bell", "Radius of the bell", 6.0, 4.5, 8.0),
        Setting::length("neck", "Radius where the bell begins", 2.4, 1.8, 3.0),
        Setting::factor("bore", "Share of the radius that is open", 0.85, 0.7, 0.92),
    ],
    build,
};

/// The radius at the mouthpiece, and how long the bell is.
const MOUTH: f64 = 0.9;
const BELL: f64 = 9.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bell, neck, bore) = (values.number("bell")?, values.number("neck")?, values.number("bore")?);
    let stretches = values.number("fit")? > 0.5;

    stage.step("Path", "The middle of the horn: long and nearly straight, then bent upwards.");
    let middle = [
        Vec3::new(-42.0, 0.0, 22.0),
        Vec3::new(-22.0, 0.0, 12.0),
        Vec3::new(-2.0, 0.0, 4.5),
        Vec3::new(12.0, 0.0, 4.5),
        Vec3::new(20.0, 0.0, 9.0),
    ];
    let path = Spline::through_with(&middle, false, &[None; 5])?;
    let (low, high) = path.domain();
    let path = Segment { curve: Curve::Spline(path.into()), start: low, end: high };
    let Curve::Spline(curve) = &path.curve else { return Err(Error::broken("a path that is no spline")) };
    let (start, first) = (path.start_point(), curve.derivatives(low)[1]);
    let (joint, last) = (path.end_point(), curve.derivatives(high)[1]);
    let way = first.unit().ok_or_else(|| Error::broken("a path without a start"))?;
    let onward = last.unit().ok_or_else(|| Error::broken("a path without an end"))?;

    stage.step(
        "Tube",
        format!("A ring of {MOUTH} mm radius with a hole in it, carried along the path while it grows to {neck} mm."),
    );
    // The circle begins at the front, in the half that the copy leaves out: see made/faults/sweep.md.
    let place = Frame::new(start, way, -Vec3::Y).ok_or_else(plane)?;
    let outline = [circle(Vec3::ZERO, MOUTH), round_hole(Vec3::ZERO, MOUTH * bore)];
    let step = Sweep {
        place,
        borders: &outline,
        path: std::slice::from_ref(&path),
        keeps_direction: false,
        twist: 0.0,
        scale: neck / MOUTH,
        solid: true,
    };
    let tube = sweep(&mut stage.shapes, &step)?;
    // A ring that grows evenly is a truncated cone, bent: its middle stays on the path.
    let length = integral(low, high, &curve.knots, |t| curve.derivatives(t)[1].length());
    let ring = PI * (1.0 - bore * bore);
    let volume = ring * length * (MOUTH * MOUTH + MOUTH * neck + neck * neck) / 3.0;
    let tube_volume = measure(&stage.shapes, &tube)?.volume;
    stage.proof("Volume of the tube", tube_volume, "mm³", volume);
    let whole = tube.clone();
    stage.show("Tube", Look::Wood, tube)?;

    let fit = if stretches { Fit::Stretch } else { Fit::Scale };
    stage.step("Bell", format!("The ring goes straight on for {BELL} mm and follows the guide out to {bell} mm."));
    let side = Vec3::Y.cross(onward).unit().ok_or_else(plane)?;
    // Along the bell and away from its middle, so that it begins in the direction of the tube.
    let flare = [0.0, 0.35, 0.65, 0.85, 1.0]
        .map(|share: f64| joint + onward * (BELL * share) + side * (neck + (bell - neck) * share.powi(3)));
    let guide = Spline::through_with(&flare, false, &[None; 5])?;
    let (a, b) = guide.domain();
    let across = |u: f64| (guide.point(u) - joint).dot(side);
    let grown = |u: f64| {
        let along = guide.derivatives(u)[1].dot(onward);
        let size = across(u);
        along * size * if stretches { neck } else { size }
    };
    let volume = ring * integral(a, b, &guide.knots, grown);
    let guide = [Segment { curve: Curve::Spline(guide.into()), start: a, end: b }];
    let straight = [line(joint, joint + onward * BELL)?];
    let place = Frame::new(joint, onward, side).ok_or_else(plane)?;
    let outline = [circle(Vec3::ZERO, neck), round_hole(Vec3::ZERO, neck * bore)];
    let step = Sweep {
        place,
        borders: &outline,
        path: &straight,
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    let ways = Ways { stand: Stand::Guide { curve: &guide, fit, even: false }, ..Ways::default() };
    let flared = sweep_by(&mut stage.shapes, &step, &ways)?;
    stage.proof("Volume of the bell", measure(&stage.shapes, &flared)?.volume, "mm³", volume);
    let bell_whole = flared.clone();
    stage.show("Bell", Look::Wood, flared)?;

    stage.step("Cut open", "A second horn in front, without its front half: the hole goes through from end to end.");
    let front = block(&mut stage.shapes, Vec3::new(-60.0, -20.0, -10.0), Vec3::new(50.0, 0.0, 45.0))?;
    let away = Matrix { origin: Vec3::new(3.0, -17.0, 0.0), ..Matrix::IDENTITY };
    let half = cut(&stage.shapes, &whole, &[&front])?;
    let measured = measure(&stage.shapes, &half)?.volume;
    stage.proof("Volume of the tube cut in half", measured, "mm³", tube_volume / 2.0);
    let half = moved(&mut stage.shapes, &half, &away)?;
    stage.show("Tube, cut open", Look::Yellow, half)?;
    let half = cut(&stage.shapes, &bell_whole, &[&front])?;
    let half = moved(&mut stage.shapes, &half, &away)?;
    stage.show("Bell, cut open", Look::Yellow, half)?;

    stage
        .step("Mouthpiece, ring and feet", "Brass at the small end and around the joint, and two feet under the body.");
    let cup = cone(
        &mut stage.shapes,
        End { centre: start - way * 2.4, radius: MOUTH + 0.8 },
        End { centre: start, radius: MOUTH },
    )?;
    let hollow = cone(
        &mut stage.shapes,
        End { centre: start - way * 3.0, radius: MOUTH + 0.8 },
        End { centre: start - way * 0.6, radius: MOUTH * 0.4 },
    )?;
    let cup = cut(&stage.shapes, &cup, &[&hollow])?;
    stage.show("Mouthpiece", Look::Brass, cup)?;
    let outer = cone(
        &mut stage.shapes,
        End { centre: joint - onward * 0.6, radius: neck + 0.45 },
        End { centre: joint + onward * 0.6, radius: neck + 0.45 },
    )?;
    let inner = cone(
        &mut stage.shapes,
        End { centre: joint - onward * 1.0, radius: neck * 0.98 },
        End { centre: joint + onward * 1.0, radius: neck * 0.98 },
    )?;
    let band = cut(&stage.shapes, &outer, &[&inner])?;
    stage.show("Ring at the joint", Look::Brass, band)?;
    let front = Frame::new(Vec3::new(0.0, 1.2, 0.0), -Vec3::Y, Vec3::X).ok_or_else(plane)?;
    // It ends below the middle of the tube, which lies 4.5 mm up there or a little lower.
    let corners = [at(0.0, -3.0), at(10.0, -3.0), at(6.5, 2.0), at(3.5, 2.0)];
    let leg = raise(&mut stage.shapes, &front, &[polygon(&corners)?], 2.4)?;
    let base = raise(
        &mut stage.shapes,
        &front,
        &[polygon(&[at(-1.0, -4.0), at(11.0, -4.0), at(11.0, -3.0), at(-1.0, -3.0)])?],
        2.4,
    )?;
    let foot = join(&stage.shapes, &[&leg, &base])?;
    stage.show("Foot", Look::Green, foot)?;
    // A second, taller foot under the thin end.
    let corners = [at(-31.0, -3.0), at(-21.0, -3.0), at(-24.5, 12.4), at(-27.5, 12.4)];
    let leg = raise(&mut stage.shapes, &front, &[polygon(&corners)?], 2.4)?;
    let corners = [at(-32.0, -4.0), at(-20.0, -4.0), at(-20.0, -3.0), at(-32.0, -3.0)];
    let base = raise(&mut stage.shapes, &front, &[polygon(&corners)?], 2.4)?;
    let second = join(&stage.shapes, &[&leg, &base])?;
    stage.show("Second foot", Look::Green, second)
}

/// The integral of a smooth function over a spline, five points between each two knots.
fn integral(low: f64, high: f64, knots: &[f64], value: impl Fn(f64) -> f64) -> f64 {
    let points = [
        (0.0, 128.0 / 225.0),
        (0.538_469_310_105_683, 0.478_628_670_499_366_5),
        (0.906_179_845_938_664, 0.236_926_885_056_189_1),
    ];
    let mut stops: Vec<f64> = knots.iter().copied().filter(|k| *k >= low && *k <= high).collect();
    stops.dedup();
    let mut sum = 0.0;
    for span in stops.windows(2) {
        // Cut once more, for functions that are not polynomials.
        for part in 0..8 {
            let half = (span[1] - span[0]) / 16.0;
            let middle = span[0] + half * (2.0 * f64::from(part) + 1.0);
            for (x, weight) in points {
                sum += half * weight * value(middle + half * x);
                if x > 0.0 {
                    sum += half * weight * value(middle - half * x);
                }
            }
        }
    }
    sum
}

fn plane() -> Error {
    Error::broken("a plane without a direction")
}
