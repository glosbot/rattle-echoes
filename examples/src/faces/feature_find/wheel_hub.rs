// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wheel hub from the lathe: a flange with a bolt circle, a hub with a stepped bore and a grease hole through its side.

use super::{VARIANTS, foreign, found};
use crate::draw::{arc, at, border, line, rod};
use crate::{Example, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Vec3,
    curve::Segment,
    cut,
    hole::{Depth, Hole, Mouth, hole},
    inspect::{Bottom, HoleKind, Pattern, hole_groups},
    solid::{Revolve, revolve},
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "wheel_hub",
    name: "Wheel hub from a file",
    about: "A turned wheel hub comes as a STEP file. Its bolt holes are found as equal holes on a circle, its bore with \
            the recess for the bearing as a counterbore, the grease hole as a hole that opens into the bore, and the \
            rounded foot and bevelled rims with their sizes.",
    look_at: "The coloured copy shows holes in blue, the hub that stands on the flange in steel, the rounded foot in \
              yellow and bevels in copper. The thin lines are the hole axes. Change the number of bolts.",
    variants: VARIANTS,
    settings: &[
        Setting::count("bolts", "Bolts on the circle", 5, 4, 8),
        Setting::length("bolt", "Diameter of the bolt holes", 11.0, 9.0, 13.0),
        Setting::length("foot", "Radius at the foot of the hub", 5.0, 3.0, 7.0),
        Setting::length("tall", "Height of the hub", 30.0, 24.0, 36.0),
        Setting::length("rim", "Bevel of the rims", 1.5, 0.8, 2.0),
    ],
    build,
};

/// Radius and thickness of the flange, radius of the hub and of the bolt circle.
const FLANGE: f64 = 62.0;
const THICK: f64 = 10.0;
const HUB: f64 = 30.0;
const CIRCLE: f64 = 47.0;
/// The bore, the wider recess for the bearing at its top and how deep it goes, and the grease hole.
const BORE: f64 = 15.0;
const SEAT: f64 = 21.0;
const SEAT_DEEP: f64 = 8.0;
const GREASE: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bolts, bolt) = (values.count("bolts")?, values.number("bolt")?);
    let (foot, tall, rim) = (values.number("foot")?, values.number("tall")?, values.number("rim")?);

    stage.step("Turn the part", "Flange, hub and stepped bore in one turn, then the grease hole and the bolt holes.");
    let made = part(&mut stage.shapes, bolts, bolt, foot, tall, rim)?;

    stage.step("Send it as a file", "The part is written as a STEP file and read back: only faces and edges are left.");
    let body = foreign(stage, &made)?;

    stage.step("Recognise", "Every feature is found on the faces and edges and given a colour of its own.");
    let found = found(stage, &body, Vec3::X * (2.0 * FLANGE + 26.0), 4.0)?;
    stage.proof("Holes", found.holes.len() as f64, "", f64::from(bolts) + 2.0);
    let groups = hole_groups(&found.holes);
    let circle = groups.iter().find_map(|g| match g.pattern {
        Some(Pattern::Circle { radius, count, .. }) => Some((radius, count)),
        _ => None,
    });
    // Four bolts on a circle are a square grid as well, and are named so.
    if bolts > 4 {
        let (radius, count) = circle.ok_or_else(|| Error::broken("a bolt circle"))?;
        stage.proof("Bolt circle, radius", radius, "mm", CIRCLE);
        stage.proof("Bolt circle, holes", count as f64, "", f64::from(bolts));
    }
    let one =
        found.holes.iter().find(|h| h.kind == HoleKind::Countersink).ok_or_else(|| Error::broken("a bolt hole"))?;
    stage.proof("Bolt hole, diameter", one.diameter, "mm", bolt);
    let bore = found.holes.iter().find(|h| h.kind == HoleKind::Counterbore).ok_or_else(|| Error::broken("the bore"))?;
    stage.proof("Bore, diameter", bore.diameter, "mm", 2.0 * BORE);
    stage.proof("Bearing seat, diameter", bore.mouth_diameter, "mm", 2.0 * SEAT);
    stage.proof("Bearing seat, depth", bore.mouth_depth, "mm", SEAT_DEEP);
    let grease = found.holes.iter().find(|h| h.bottom == Bottom::Hollow).ok_or_else(|| Error::broken("grease hole"))?;
    stage.proof("Grease hole, diameter", grease.diameter, "mm", 2.0 * GREASE);
    let hub = found.bosses.first().ok_or_else(|| Error::broken("the hub"))?;
    stage.proof("Hub, diameter", hub.diameter, "mm", 2.0 * HUB);
    stage.proof("Hub, height above the flange", hub.height, "mm", tall);
    let round = found.roundings.first().ok_or_else(|| Error::broken("the foot"))?;
    stage.proof("Foot, radius", round.radius, "mm", foot);
    stage.note("Bevels of the rims, width", rim * 2f64.sqrt(), "mm");
    let rims = found.bevels.iter().filter(|b| (b.width - rim * 2f64.sqrt()).abs() < 1e-6 && b.length > 100.0).count();
    stage.proof("Bevels of the rims", rims as f64, "", 3.0);
    Ok(())
}

fn part(shapes: &mut Shapes, bolts: u32, bolt: f64, foot: f64, tall: f64, rim: f64) -> Result<Body> {
    let top = THICK + tall;
    let body = turned(shapes, foot, top, rim)?;
    let middle = THICK + tall / 2.0;
    let grease = rod(shapes, Vec3::new(0.0, 0.0, middle), Vec3::new(HUB + 4.0, 0.0, middle), GREASE)?;
    let body = cut(shapes, &body, &[&grease])?;
    let faces = topology(shapes, &body)?;
    let places: Vec<Axis> = (0..bolts)
        .map(|i| {
            let (sin, cos) = (TAU * f64::from(i) / f64::from(bolts) + PI / 2.0).sin_cos();
            Axis { origin: Vec3::new(CIRCLE * cos, CIRCLE * sin, THICK), direction: -Vec3::Z }
        })
        .collect();
    let mouth = Mouth::Sink { diameter: bolt + 4.0, angle: PI / 2.0, recess: 0.0 };
    hole(shapes, &body, &faces, &places, &Hole { mouth, ..Hole::new(bolt, Depth::Through) })
}

/// Flange, hub and bore in one turn of their half outline: in the sketch x is the radius and y the height.
fn turned(shapes: &mut Shapes, foot: f64, top: f64, rim: f64) -> Result<Body> {
    let seat = top - SEAT_DEEP;
    let mut pieces = Vec::new();
    let lower = [(BORE, 0.0), (FLANGE - rim, 0.0), (FLANGE, rim), (FLANGE, THICK - rim), (FLANGE - rim, THICK)];
    let upper = [(HUB, top - rim), (HUB - rim, top), (SEAT, top), (SEAT, seat), (BORE, seat)];
    let straight = |pieces: &mut Vec<Segment>, from: (f64, f64), to: (f64, f64)| -> Result<()> {
        pieces.push(line(at(from.0, from.1), at(to.0, to.1))?);
        Ok(())
    };
    for pair in lower.windows(2) {
        straight(&mut pieces, pair[0], pair[1])?;
    }
    // Along the top of the flange, round the foot and up the hub.
    straight(&mut pieces, lower[4], (HUB + foot, THICK))?;
    pieces.push(arc(at(HUB + foot, THICK + foot), foot, 1.5 * PI, PI));
    straight(&mut pieces, (HUB, THICK + foot), upper[0])?;
    for pair in upper.windows(2) {
        straight(&mut pieces, pair[0], pair[1])?;
    }
    straight(&mut pieces, upper[4], lower[0])?;
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place, borders: &[border(pieces)], axis, start: 0.0, end: TAU, solid: true })
}
