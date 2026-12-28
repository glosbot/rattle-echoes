// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A model railway: one curve is drawn, and ballast, rails and platform run beside it.

use crate::draw::{arc, at, block, level, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3,
    curve::{Curve, Segment},
    join,
    solid::{End, cone},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "model_railway",
    name: "Model railway",
    about: "Only the middle of the track is drawn: a straight piece and three arcs that run into each other. The \
            edges of the ballast bed, the two rails and the platform are curves beside it, each at its own distance, so \
            they stay parallel through every bend, also where it turns the other way.",
    look_at: "Widen the gauge or the bed: everything moves out on one side and in on the other. The outer rail is \
              longer than the inner one by the gauge times 2 pi, whatever the shape of the loop.",
    variants: &["beside a curve, in a plane and in space"],
    settings: &[
        Setting::length("gauge", "Gauge of the track", 20.0, 16.0, 24.0),
        Setting::length("bed", "Width of the ballast bed", 40.0, 36.0, 48.0),
        Setting::factor("drive", "How far round the engine is", 0.1, 0.0, 1.0),
        Setting::length("waist", "How high the middle of the far side arches", 110.0, 90.0, 140.0),
    ],
    build,
};

/// Half the distance between the middles of the two end arcs, and their radius.
const ENDS: f64 = 100.0;
const ROUND: f64 = 80.0;
/// Heights of the top of the ballast, the sleepers and the rails.
const BED: f64 = 4.0;
const SLEEPER: f64 = 6.0;
const RAIL: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (gauge, bed) = (values.number("gauge")?, values.number("bed")?);
    // The middle of the far arc lies `waist` above the line between the two end middles; it touches both end circles.
    let waist = values.number("waist")?;
    let far = ENDS.hypot(waist) - ROUND;
    let lean = waist.atan2(ENDS);
    let [left, right, top] = [at(-ENDS, 0.0), at(ENDS, 0.0), at(0.0, waist)];
    let middle = [
        line(at(-ENDS, -ROUND), at(ENDS, -ROUND))?,
        arc(right, ROUND, -FRAC_PI_2, PI - lean),
        arc(top, far, -lean, lean - PI),
        arc(left, ROUND, lean, 3.0 * FRAC_PI_2),
    ];
    let long = |piece: &Segment| match piece.curve {
        Curve::Circle { radius, .. } => radius * (piece.end - piece.start).abs(),
        _ => (piece.end - piece.start).abs(),
    };
    let length: f64 = middle.iter().map(long).sum();
    let back = |piece: Segment| Segment { start: piece.end, end: piece.start, ..piece };
    // The loop runs counter-clockwise, so a distance above 0 lies outside.
    let beside = |distance: f64| -> Result<Vec<Segment>> {
        middle.iter().map(|piece| piece.offset(Vec3::Z, distance, 1e-7)).collect()
    };
    // The two borders of a strip between two distances.
    let strip = |outer: f64, inner: f64| -> Result<[Vec<(u32, Segment)>; 2]> {
        let outer = (0..).zip(beside(outer)?).collect();
        let inner = (0..).zip(beside(inner)?.into_iter().rev().map(back)).collect();
        Ok([outer, inner])
    };
    // The place and the direction after a length along the middle.
    let here = |mut s: f64| -> Result<(Vec3, Vec3)> {
        s = s.rem_euclid(length);
        let mut number = 0;
        while s > long(&middle[number]) && number + 1 < middle.len() {
            s -= long(&middle[number]);
            number += 1;
        }
        let piece = &middle[number];
        let bend = piece.curve.bend(piece.at_length(s)?)?;
        Ok((bend.point, if piece.end > piece.start { bend.tangent } else { -bend.tangent }))
    };

    stage.step("Board", "A green board, 400 x 240 mm.");
    let body = block(&mut stage.shapes, Vec3::new(-198.0, -122.0, -8.0), Vec3::new(202.0, 122.0, 0.0))?;
    stage.show("Board", Look::Green, body)?;

    stage.step("Ballast", "Two curves beside the middle are the edges of the bed, 4 mm high.");
    let edges = strip(bed / 2.0, -bed / 2.0)?;
    let body = raise(&mut stage.shapes, &level(0.0), &edges, BED)?;
    let volume = echoes_kernel::examine(&stage.shapes, &body)?.1?.volume;
    stage.proof("Volume of the ballast", volume, "mm³", BED * bed * length);
    stage.show("Ballast bed", Look::Grey, body)?;

    stage.step("Sleepers", "Wooden sleepers at equal steps of about 12 mm along the middle line, square to it.");
    let mut sleepers = Vec::new();
    // A whole number of sleepers, so that the last gap is like all others.
    let count = (length / 12.0).round() as u32;
    for k in 0..count {
        let (point, way) = here(length * f64::from(k) / f64::from(count))?;
        let side = at(way.y, -way.x);
        let frame = Frame { origin: point + Vec3::Z * BED, x: side, y: way, z: side.cross(way) };
        let half = gauge / 2.0 + 4.0;
        let outline = crate::draw::rectangle(at(-half, -2.0), at(half, 2.0))?;
        // The frame looks down or up by the order of its axes; the sleeper grows upwards either way.
        let (from, to) = if frame.z.z > 0.0 { (0.0, SLEEPER - BED) } else { (-(SLEEPER - BED), 0.0) };
        let moved = Frame { origin: frame.origin + frame.z * from, ..frame };
        sleepers.push(raise(&mut stage.shapes, &moved, &[outline], to - from)?);
    }
    stage.show("Sleepers", Look::Wood, together(&sleepers)?)?;

    stage.step("Rails", "Each rail lies half the gauge beside the middle, 2.4 mm wide.");
    let (mut lengths, mut tops) = (Vec::new(), Vec::new());
    for way in [1.0, -1.0] {
        let line = way * gauge / 2.0;
        lengths.push(beside(line)?.iter().map(long).sum::<f64>());
        tops.push(raise(&mut stage.shapes, &level(SLEEPER), &strip(line + 1.2, line - 1.2)?, RAIL - SLEEPER)?);
    }
    stage.proof("Outer rail longer than the inner one", lengths[0] - lengths[1], "mm", 2.0 * PI * gauge);
    stage.show("Rails", Look::Steel, together(&tops)?)?;

    stage.step("Platform", "A part of the middle curve, moved inwards twice, and its two ends closed.");
    // Part of the straight piece, moved inwards, which is to the left.
    let part = line(at(-70.0, -ROUND), at(70.0, -ROUND))?;
    let near = part.offset(Vec3::Z, -(bed / 2.0 + 2.0), 1e-7)?;
    let away = part.offset(Vec3::Z, -(bed / 2.0 + 18.0), 1e-7)?;
    let outline = vec![
        (0, near.clone()),
        (1, line(near.end_point(), away.end_point())?),
        (2, back(away.clone())),
        (3, line(away.start_point(), near.start_point())?),
    ];
    let body = raise(&mut stage.shapes, &level(0.0), &[outline], 9.0)?;
    stage.show("Platform", Look::White, body)?;

    stage.step("Engine and wagons", "They stand on the middle curve, turned along it.");
    let drive = values.number("drive")? * length;
    for (number, (name, look)) in
        [("Engine", Look::Red), ("First wagon", Look::Blue), ("Second wagon", Look::Yellow)].into_iter().enumerate()
    {
        let (point, way) = here(drive - 40.0 * number as f64)?;
        let side = at(way.y, -way.x);
        let here = |along: f64, across: f64, up: f64| point + way * along + side * across + Vec3::Z * up;
        let mut wheels = Vec::new();
        for (along, across) in [(-10.0, -1.0), (10.0, -1.0), (-10.0, 1.0), (10.0, 1.0)] {
            let from = across * (gauge / 2.0 - 1.2);
            let to = across * (gauge / 2.0 + 1.8);
            wheels.push(rod(&mut stage.shapes, here(along, from, RAIL + 4.5), here(along, to, RAIL + 4.5), 4.5)?);
        }
        stage.show(format!("{name}: wheels"), Look::Black, together(&wheels)?)?;
        let deck = rod(&mut stage.shapes, here(-17.0, 0.0, RAIL + 12.0), here(17.0, 0.0, RAIL + 12.0), 6.0)?;
        let top = if number == 0 {
            let boiler = rod(&mut stage.shapes, here(-6.0, 0.0, RAIL + 21.0), here(16.0, 0.0, RAIL + 21.0), 7.5)?;
            let chimney = rod(&mut stage.shapes, here(11.0, 0.0, RAIL + 25.0), here(11.0, 0.0, RAIL + 36.0), 3.0)?;
            let cab = rod(&mut stage.shapes, here(-11.0, 0.0, RAIL + 15.0), here(-11.0, 0.0, RAIL + 34.0), 9.0)?;
            join(&stage.shapes, &[&deck, &boiler, &chimney, &cab])?
        } else {
            let load = rod(&mut stage.shapes, here(-14.0, 0.0, RAIL + 22.0), here(14.0, 0.0, RAIL + 22.0), 8.0)?;
            join(&stage.shapes, &[&deck, &load])?
        };
        stage.show(name, look, top)?;
    }

    stage.step("Trees", "A few inside the loop and outside.");
    let mut trees = Vec::new();
    for (x, y) in [(-105.0, 5.0), (-75.0, -10.0), (75.0, -5.0), (112.0, 8.0), (-175.0, 95.0), (178.0, 92.0)] {
        let [foot, tip] = [0.0, 34.0].map(|z| Vec3::new(x, y, z));
        trees.push(cone(&mut stage.shapes, End { centre: foot, radius: 11.0 }, End { centre: tip, radius: 0.0 })?);
    }
    stage.show("Trees", Look::Green, together(&trees)?)
}
