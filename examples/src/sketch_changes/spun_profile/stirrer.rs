// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An axial turbine runner with tilted blades, and the ring around it whose bore follows the room that they sweep.

use super::{drawn, outlines};
use crate::draw::{arc, at, block, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Result, Vec3, common,
    curve::Curve,
    join, measure, moved,
    solid::{Revolve, revolve, sphere},
    turn,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "stirrer",
    name: "Turbine runner in its ring",
    about: "The runner of a small water turbine turns inside a ring that guides the water. The ring has to come as close \
            to the tilted blades as it can without touching them. Its bore is the largest outline of the turning runner, \
            moved outwards by the gap: the tips of the blades are ground round, so the outline is an arc.",
    look_at: "The ring is open by a quarter. The orange wires are the outline of the runner. Raise the pitch and the \
              blades reach higher and lower, and the ring has to follow them over a taller band.",
    variants: &["largest outline of a turned body, for lathes"],
    settings: &[
        Setting::count("blades", "Blades", 4, 3, 6),
        Setting::angle("pitch", "Pitch of the blades", 40.0, 20.0, 60.0),
        Setting::length("gap", "Gap between blade and ring", 2.0, 1.0, 5.0),
        Setting::length("radius", "Radius of the blade tips", 52.0, 42.0, 60.0),
    ],
    build,
};

/// Radius of the hub and half its height, half the width of a blade and its thickness, and the wall of the ring.
const HUB: f64 = 16.0;
const HUB_HALF: f64 = 18.0;
const HALF: f64 = 17.0;
const THICK: f64 = 3.0;
const WALL: f64 = 5.0;
const AXIS: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (blades, pitch, gap) = (values.count("blades")?, values.number("pitch")?.to_radians(), values.number("gap")?);
    let tip = values.number("radius")?;

    stage.step("Runner", "A hub on a shaft, with flat blades tilted by the pitch and their tips ground to a ball.");
    let mut body = rod(&mut stage.shapes, Vec3::Z * -HUB_HALF, Vec3::Z * HUB_HALF, HUB)?;
    let shaft = rod(&mut stage.shapes, Vec3::Z * (HUB_HALF - 1.0), Vec3::Z * 60.0, 7.0)?;
    body = join(&stage.shapes, &[&body, &shaft])?;
    for i in 0..blades {
        let blade = blade(stage, pitch, tip)?;
        let around = turn(&AXIS, TAU * f64::from(i) / f64::from(blades))?;
        let blade = moved(&mut stage.shapes, &blade, &around)?;
        body = join(&stage.shapes, &[&body, &blade])?;
    }
    stage.show("Runner", Look::Brass, body.clone())?;

    stage.step("Outline", "The largest distance from the shaft at every height: the room that the runner sweeps.");
    let found = outlines(&stage.shapes, &body, &AXIS)?;
    let front = Vec3::new(1.0, -1.0, 0.0) * 0.5_f64.sqrt();
    let back = Vec3::new(-1.0, -1.0, 0.0) * 0.5_f64.sqrt();
    let [one, two] = [front, back].map(|side| drawn(&mut stage.shapes, &found, &AXIS, side, 0.9));
    stage.mark("Outline, right", one?)?;
    stage.mark("Outline, left", two?)?;

    stage.step("Ring", "Its bore is the outline of the blades, moved outwards by the gap.");
    // The arc of the blade tips, and how high and low it goes
    let arc = found[0].iter().find(|piece| matches!(piece.curve, Curve::Circle { .. }));
    let arc = arc.ok_or_else(|| Error::broken("the outline of the blades is no arc"))?;
    let (one, two) = (arc.start_point(), arc.end_point());
    let ring = ring_around(stage, [one.x.min(two.x), one.x.max(two.x)], tip + gap, front)?;
    stage.show("Ring, open by a quarter", Look::Blue, ring)?;

    // A flat blade tilted by the pitch reaches this high and low, and its round tip lies on a ball
    let high = HALF * pitch.sin() + THICK / 2.0 * pitch.cos();
    stage.proof("Height of the arc", (two.x - one.x).abs(), "mm", 2.0 * high);
    stage.proof("Distance of the arc's ends from the axis", one.y, "mm", tip.mul_add(tip, -high * high).sqrt());
    stage.note("Bore of the ring at the middle", 2.0 * (tip + gap), "mm");
    stage.note("Volume of the runner", measure(&stage.shapes, &body)?.volume, "mm³");
    Ok(())
}

/// A blade along x, flat side square to z until it is tilted about its own length, its end cut to a ball round the
/// middle of the hub.
fn blade(stage: &mut Stage, pitch: f64, tip: f64) -> Result<Body> {
    let flat =
        block(&mut stage.shapes, Vec3::new(HUB - 4.0, -HALF, -THICK / 2.0), Vec3::new(tip + 4.0, HALF, THICK / 2.0))?;
    let tilt = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, pitch)?;
    let tilted = moved(&mut stage.shapes, &flat, &tilt)?;
    let ball = sphere(&mut stage.shapes, Vec3::ZERO, tip)?;
    common(&stage.shapes, &[&tilted, &ball])
}

/// The ring between two heights with a ball-shaped bore, open by a quarter towards the front.
fn ring_around(stage: &mut Stage, [low, high]: [f64; 2], bore: f64, side: Vec3) -> Result<Body> {
    let across = |h: f64| bore.mul_add(bore, -h * h).sqrt();
    let outer = bore + WALL;
    let inner = arc(at(0.0, 0.0), bore, across(high).atan2(high), across(low).atan2(low));
    let inner = inner.reversed();
    let pieces = [
        line(at(high, across(high)), at(high, outer))?,
        line(at(high, outer), at(low, outer))?,
        line(at(low, outer), at(low, across(low)))?,
        inner,
    ];
    let borders = [(0..).zip(pieces).collect()];
    let place = super::plane(&AXIS, side);
    let step = Revolve { place, borders: &borders, axis: AXIS, start: 0.0, end: 0.75 * TAU, solid: true };
    revolve(&mut stage.shapes, &step)
}
