// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A closed curve on a ball: the seam between its two pieces of leather, with a stitch at every step.

use super::card;
use crate::draw::{at, circle, line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    cut, measure,
    solid::{Sweep, sphere, sweep},
    surface::Surface,
};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "stitched_ball",
    name: "Ball with a stitched seam",
    about: "Two equal pieces of leather cover this ball. Their seam is drawn flat, with the angle around the ball to the \
            right and the angle above its middle upwards, and then laid onto the ball. The groove follows it, and every \
            red stitch goes from one place of the drawing to another.",
    look_at: "The card behind the ball is the flat drawing: compare its wave with the seam. Change the swing of the seam, \
              and the two pieces of leather get wider or narrower, but always stay equal.",
    variants: &["drawn in the parameters of the surface"],
    settings: &[
        Setting::angle("top", "Highest place of the seam", 66.0, 50.0, 72.0),
        Setting::count("stitches", "Pairs of stitches", 40, 16, 48),
        Setting::length("thread", "Thickness of the thread", 1.0, 0.5, 1.0),
        Setting::length("groove", "Width of the groove", 1.5, 0.5, 2.0),
    ],
    build,
};

/// The radius of the ball.
const RADIUS: f64 = 20.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (top, groove, thread) = (values.angle("top")?, values.number("groove")?, values.number("thread")?);

    stage.step("Ball", "A small ball of 40 mm, for a key ring. A place on it has two numbers: the angle around, and the angle above the middle.");
    let ball = sphere(&mut stage.shapes, Vec3::ZERO, RADIUS)?;
    let skin = Surface::Sphere { frame: Frame::WORLD, radius: RADIUS };
    stage.before("Plain ball", ball.clone())?;

    stage.step("Drawing", "One closed wave, drawn flat with these two angles. It swings twice to each side.");
    let flat = seam(top)?;
    let place = Frame { origin: Vec3::new(0.0, 42.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    // On the card an angle is as long as on the middle circle of the ball.
    let to_card =
        Matrix { x: Vec3::X * RADIUS, y: Vec3::Y * RADIUS, z: Vec3::Z * RADIUS, origin: at(-PI * RADIUS, 0.0) };
    let on_card = flat.moved(&to_card).ok_or_else(|| Error::broken("a drawing without a size"))?;
    let edge = at(PI * RADIUS + 4.0, 30.0);
    let (paper, wave) = card(&mut stage.shapes, &place, [-edge, edge], &[on_card], 1.0)?;
    stage.show("Card with the flat drawing", Look::Blue, paper)?;
    stage.mark("Seam, drawn flat", wave)?;

    stage.step("Seam", format!("The wave laid onto the ball. A round groove of {groove} mm follows it."));
    let seam = skin.drawn(&flat, 1e-5)?;
    // A circle carried along the seam. It begins on the outside, so the line where its tube closes stays out of the ball.
    let start = seam.start_point();
    let ahead = seam.curve.tangent(seam.start).unwrap_or(Vec3::X);
    let place = Frame::new(start, ahead, start).ok_or_else(|| Error::broken("a seam without a direction"))?;
    let (borders, path) = ([circle(Vec3::ZERO, groove / 2.0)], [seam.clone()]);
    let around =
        Sweep { place, borders: &borders, path: &path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true };
    let tool = sweep(&mut stage.shapes, &around)?;
    let ball = cut(&stage.shapes, &ball, &[&tool])?;
    stage.tool("What cuts the groove", tool)?;
    stage.note("Length of the seam", seam.length(), "mm");
    let gone = 4.0 / 3.0 * PI * RADIUS.powi(3) - measure(&stage.shapes, &ball)?.volume;
    stage.proof("Leather that the groove takes away", gone, "mm³", seam.length() * trough(groove / 2.0));
    stage.proof("Leather above the seam, half of the ball", above(&seam), "mm²", TAU * RADIUS * RADIUS);

    let pairs = values.count("stitches")?;
    stage.step(
        "Stitches",
        format!("{pairs} pairs of thread between places beside the wave, at equal steps along the seam."),
    );
    let mut left = Vec::new();
    let mut right = Vec::new();
    for number in 0..pairs {
        // The seam on the ball has the same parameter as the flat one.
        let t = seam.at_length(seam.length() * (f64::from(number) + 0.5) / f64::from(pairs))?;
        for (side, stitches) in [(1.0, &mut left), (-1.0, &mut right)] {
            let near = beside(&flat, t, side * (groove / 2.0 + 0.2 + thread / 2.0), 0.0);
            let far = beside(&flat, t, side * (groove / 2.0 + 2.8), 1.6);
            let [one, two] = [near, far].map(|p| skin.point(p.x, p.y));
            stitches.push(line(one, two)?);
        }
    }
    let threads = wires(&mut stage.shapes, left.iter().chain(&right), thread)?;
    let ball = cut(&stage.shapes, &ball, &[&threads])?;
    stage.show("Ball", Look::White, ball)?;
    stage.show("Thread", Look::Red, threads)
}

/// The seam in the two angles of the ball, once around. It runs level where it begins, so its ends meet smoothly.
fn seam(top: f64) -> Result<Segment> {
    const STEPS: u32 = 48;
    let swing = PI / 2.0 - top;
    let place = |step: u32| {
        let turn = 2.0 * TAU * f64::from(step) / f64::from(STEPS);
        at(turn / 2.0 + swing * (2.0 * turn).sin(), top * turn.cos())
    };
    let points: Vec<Vec3> = (0..=STEPS).map(place).collect();
    let curve = Spline::through(&points, Some(Vec3::X), Some(Vec3::X)).map_err(Error::refused)?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
}

/// The place in the drawing that lies so many millimetres beside the seam and further along it.
fn beside(flat: &Segment, t: f64, aside: f64, along: f64) -> Vec3 {
    let [here, way, _] = flat.curve.derivatives(t);
    // A step to the right is shorter on the ball the higher it lies.
    let narrow = here.y.cos();
    let (right, up) = (way.x * narrow, way.y);
    let length = right.hypot(up);
    let (right, up) = (right / length, up / length);
    here + at((along * right - aside * up) / narrow, along * up + aside * right) * (1.0 / RADIUS)
}

/// The area of the ball above the seam: R²(1 - sin of the height) added up over the angle around it.
fn above(seam: &Segment) -> f64 {
    const STEPS: u32 = 20_000;
    let place = |step: u32| seam.curve.point(seam.start + (seam.end - seam.start) * f64::from(step) / f64::from(STEPS));
    let strip = |step: u32| {
        let (a, b) = (place(step), place(step + 1));
        let turn = (a.x * b.y - a.y * b.x).atan2(a.x * b.x + a.y * b.y);
        turn * RADIUS * (RADIUS - (a.z + b.z) / 2.0)
    };
    (0..STEPS).map(strip).sum()
}

/// How much a round groove takes from the ball for each millimetre of its middle line. The part at a distance from the
/// centre of the ball is an arc across the groove, and it moves less far than the middle line the deeper it lies.
fn trough(groove: f64) -> f64 {
    const STEPS: u32 = 200_000;
    let across = |step: u32| {
        // Equal steps of an angle, because the arc grows quickly at the bottom of the groove.
        let part = PI / 2.0 * (f64::from(step) + 0.5) / f64::from(STEPS);
        let deep = RADIUS - groove * part.cos();
        let half = ((deep * deep + RADIUS * RADIUS - groove * groove) / (2.0 * deep * RADIUS)).acos();
        2.0 * half.sin() * deep * deep / RADIUS * groove * part.sin()
    };
    (0..STEPS).map(across).sum::<f64>() * PI / 2.0 / f64::from(STEPS)
}
