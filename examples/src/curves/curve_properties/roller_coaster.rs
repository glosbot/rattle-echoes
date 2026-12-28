// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A roller coaster: ties at equal steps along the track, and a train that is set by the length it has run.

use crate::draw::{arrow, at, block, polygon, raise, rectangle, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment, Spline},
    join,
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "roller_coaster",
    name: "Roller coaster",
    about: "A closed track that climbs and dives. The ties lie at equal steps along it, however steep or curved it is, \
            and each car of the train stands a given length behind the one before. The direction of the track turns \
            every tie and car the right way.",
    look_at: "Drive the train around: the cars keep their distance uphill and downhill and follow the direction of the \
              track. Change the spacing of the ties: there is always a whole number of them, all equally far apart.",
    variants: &["point, direction, normal, length", "place at a length along a curve, evenly spaced places"],
    settings: &[
        Setting::factor("drive", "How far round the train is", 0.22, 0.0, 1.0),
        Setting::length("spacing", "Spacing of the ties", 18.0, 14.0, 30.0),
        Setting::count("cars", "Cars", 4, 1, 6),
    ],
    build,
};

/// The places through which the middle of the track goes.
const TRACK: [(f64, f64, f64); 12] = [
    (-170.0, 0.0, 50.0),
    (-145.0, -75.0, 40.0),
    (-70.0, -90.0, 70.0),
    (0.0, -65.0, 35.0),
    (75.0, -90.0, 60.0),
    (150.0, -70.0, 40.0),
    (175.0, 5.0, 75.0),
    (140.0, 80.0, 115.0),
    (60.0, 90.0, 150.0),
    (-20.0, 65.0, 105.0),
    (-90.0, 90.0, 80.0),
    (-150.0, 70.0, 65.0),
];
/// Half the width between the rails, and the length of a car with the gap to the next.
const GAUGE: f64 = 8.0;
const CAR: f64 = 44.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (drive, spacing) = (values.number("drive")?, values.number("spacing")?);
    let points: Vec<Vec3> = TRACK.iter().map(|&(x, y, z)| Vec3::new(x, y, z)).collect();
    let spline = Spline::through_with(&points, true, &[None; 12])?;
    let (start, end) = spline.domain();
    let length = spline.length(start, end);
    let track = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
    // The place, the direction and the level way to the side.
    let place = |t: f64| -> Result<(Vec3, Vec3, Vec3)> {
        let bend = track.curve.bend(t)?;
        let side = bend.tangent.cross(Vec3::Z).unit().ok_or_else(|| Error::broken("the track is upright"))?;
        Ok((bend.point, bend.tangent, side))
    };
    let chords = |from: f64, to: f64, count: u32| {
        let at = |k: u32| track.curve.point(from + (to - from) * f64::from(k) / f64::from(count));
        (0..count).map(|k| (at(k + 1) - at(k)).length()).sum::<f64>()
    };
    stage.proof("Length of the track, also as 40 000 short straight pieces", length, "mm", chords(start, end, 40_000));

    stage.step("Ground", "A lawn under the whole ride.");
    let body = block(&mut stage.shapes, Vec3::new(-205.0, -120.0, -10.0), Vec3::new(210.0, 125.0, 0.0))?;
    stage.show("Lawn", Look::Green, body)?;

    stage.step("Rails and spine", "Two rails beside the middle of the track and a thick tube under them.");
    let beside = |off: f64, down: f64| -> Result<Segment> {
        let ts = track.evenly(85)?;
        let points = ts[..84].iter().map(|&t| place(t).map(|(p, _, side)| p + side * off - Vec3::Z * down));
        let points = points.collect::<Result<Vec<_>>>()?;
        let spline = Spline::through_with(&points, true, &[None; 84])?;
        let (start, end) = spline.domain();
        Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
    };
    for (name, off, down, thick, look) in [
        ("Left rail", -GAUGE, 0.0, 3.6, Look::Red),
        ("Right rail", GAUGE, 0.0, 3.6, Look::Red),
        ("Spine", 0.0, 7.0, 7.0, Look::Steel),
    ] {
        let curve = beside(off, down)?;
        let body = wires(&mut stage.shapes, [&curve], thick)?;
        stage.show(name, look, body)?;
    }

    stage.step("Ties", "A whole number of ties at equal steps along the length, each square to the track.");
    let count = (length / spacing).round() as usize;
    let ts = track.evenly(count + 1)?;
    stage.proof("Length of track from tie to tie", chords(ts[0], ts[1], 4000), "mm", length / count as f64);
    stage.note("Ties", count as f64, "");
    let mut ties = Vec::new();
    for &t in &ts[..count] {
        let (p, _, side) = place(t)?;
        let [a, b] = [-1.0, 1.0].map(|way| p + side * (way * (GAUGE + 2.5)) - Vec3::Z * 3.0);
        ties.push(rod(&mut stage.shapes, a, b, 2.2)?);
    }
    stage.show("Ties", Look::Grey, together(&ties)?)?;

    stage.step("Supports", "A post under every eighth of the length.");
    let mut posts = Vec::new();
    for &t in &track.evenly(17)?[..16] {
        let (p, _, _) = place(t)?;
        posts.push(rod(&mut stage.shapes, Vec3::new(p.x, p.y, 0.0), p - Vec3::Z * 9.0, 3.5)?);
    }
    stage.show("Supports", Look::White, together(&posts)?)?;

    stage.step("Train", "Each car stands where a certain length of track is reached, turned along the track.");
    let front = drive * length + 40.0;
    for car in 0..values.count("cars")? {
        let t = track.at_length((front - f64::from(car) * CAR).rem_euclid(length))?;
        let (p, way, side) = place(t)?;
        let up = side.cross(way);
        // A low open tub with a seat back at its rear and a nose plate in front.
        let tub = [
            (-11.0, 3.0),
            (11.0, 3.0),
            (11.0, 13.0),
            (8.0, 13.0),
            (8.0, 6.0),
            (-8.0, 6.0),
            (-8.0, 13.0),
            (-11.0, 13.0),
        ];
        let outlines = [
            (polygon(&tub.map(|(x, y)| at(x, y)))?, -11.0, 22.0),
            (rectangle(at(-8.0, 6.0), at(8.0, 20.0))?, -11.0, 4.0),
            (rectangle(at(-8.0, 6.0), at(8.0, 11.0))?, 8.0, 3.0),
        ];
        let mut walls = Vec::new();
        for (outline, along, long) in outlines {
            let frame = Frame { origin: p + way * along, x: -side, y: up, z: way };
            walls.push(raise(&mut stage.shapes, &frame, &[outline], long)?);
        }
        let body = join(&stage.shapes, &walls.iter().collect::<Vec<_>>())?;
        let look = if car == 0 { Look::Yellow } else { Look::Blue };
        stage.show(format!("Car {}", car + 1), look, body)?;
        if car == 0 {
            let from = p + up * 27.0 + way * 6.0;
            let body = arrow(&mut stage.shapes, from, from + way * 42.0, 4.5)?;
            stage.mark("Direction of the track at the first car", body)?;
        }
    }
    Ok(())
}
