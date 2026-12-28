// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A winding road whose posts mark where it bends most, least, and turns the other way.

use crate::draw::{at, block, level, polygon, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment, Spline, curve_tools::Special},
    solid::{End, cone},
};
use std::f64::consts::TAU;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "mountain_road",
    name: "Winding country road with marker posts",
    about: "A road planner wants warning posts where the road bends hardest, passing places where it is straightest \
            and a sign where a left bend turns into a right one. All these places are found on the middle line of the \
            road, and the sharpest bend gets the circle that fits it.",
    look_at: "Red posts stand on the outside of the sharpest places, blue ones where the road bends least, white ones \
              where it changes sides. Pull the hairpin or the big bend: the posts move with the road.",
    variants: &[
        "where a curve bends most and least, and its turning points",
        "place at a length along a curve, evenly spaced places",
    ],
    settings: &[
        Setting::length("hairpin", "How far the hairpin reaches", 105.0, 85.0, 115.0),
        Setting::length("dip", "How far the lower bend swings", 75.0, 45.0, 90.0),
    ],
    build,
};

/// Half the width of the road.
const HALF: f64 = 10.0;
/// Where the fir trees stand.
const TREES: [(f64, f64); 9] = [
    (-165.0, 70.0),
    (-140.0, 100.0),
    (-175.0, -20.0),
    (-5.0, -15.0),
    (25.0, -80.0),
    (-55.0, -110.0),
    (105.0, 25.0),
    (175.0, -100.0),
    (45.0, 108.0),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (hairpin, dip) = (values.number("hairpin")?, values.number("dip")?);
    let points = [
        at(-185.0, -75.0),
        at(-115.0, -85.0),
        at(-50.0, -55.0),
        at(-60.0, -5.0),
        at(-hairpin, 25.0),
        at(-90.0, 65.0),
        at(-20.0, 70.0),
        at(35.0, 30.0),
        at(70.0, -dip),
        at(135.0, -50.0),
        at(140.0, 30.0),
        at(122.0, 76.0),
        at(182.0, 92.0),
    ];
    let spline = Spline::through(&points, None, None).map_err(Error::refused)?;
    let (start, end) = spline.domain();
    let road = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
    let side = |way: Vec3| at(-way.y, way.x);

    stage.step("Land", "The ground with a few fir trees.");
    let body = block(&mut stage.shapes, Vec3::new(-200.0, -130.0, -12.0), Vec3::new(200.0, 125.0, 0.0))?;
    stage.show("Ground", Look::Green, body)?;
    let (mut trunks, mut crowns) = (Vec::new(), Vec::new());
    for (x, y) in TREES {
        let up = |z: f64| Vec3::new(x, y, z);
        trunks.push(rod(&mut stage.shapes, up(0.0), up(12.0), 4.0)?);
        crowns.push(cone(
            &mut stage.shapes,
            End { centre: up(12.0), radius: 13.0 },
            End { centre: up(42.0), radius: 0.0 },
        )?);
    }
    stage.show("Trunks", Look::Wood, together(&trunks)?)?;
    stage.show("Fir trees", Look::Green, together(&crowns)?)?;

    stage.step("Road", "20 mm wide beside its middle line, with a dash at every 16 mm of length.");
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for &t in &road.evenly(181)? {
        let bend = road.curve.bend(t)?;
        left.push(bend.point + side(bend.tangent) * HALF);
        right.push(bend.point - side(bend.tangent) * HALF);
    }
    right.extend(left.into_iter().rev());
    let body = raise(&mut stage.shapes, &level(0.0), &[polygon(&right)?], 2.0)?;
    stage.show("Road", Look::Black, body)?;
    let mut dashes = Vec::new();
    for &t in &road.every(16.0)? {
        let bend = road.curve.bend(t)?;
        let [a, b] = [-3.5, 3.5].map(|way| bend.point + bend.tangent * way + Vec3::Z * 2.2);
        dashes.push(rod(&mut stage.shapes, a, b, 0.9)?);
    }
    stage.show("Dashes", Look::Yellow, together(&dashes)?)?;

    stage.step("Posts", "At every special place of the middle line a post: red, blue or white.");
    let found = road.special_places()?;
    let mut posts = [Vec::new(), Vec::new(), Vec::new()];
    let mut sharpest: Option<(f64, f64)> = None;
    for place in &found {
        let bend = road.curve.bend(place.at)?;
        // Outside of the bend; at a turning point the road has no outside, so to the left.
        let out = bend.normal.map_or_else(|| side(bend.tangent), |normal| -normal);
        let out = if place.kind == Special::Turning { side(bend.tangent) } else { out };
        let foot = bend.point + out * (HALF + 7.0);
        let (kind, height) = match place.kind {
            Special::Most => (0, 30.0),
            Special::Least => (1, 20.0),
            Special::Turning => (2, 20.0),
        };
        posts[kind].push(rod(&mut stage.shapes, foot, foot + Vec3::Z * height, 4.5)?);
        if place.kind == Special::Most && sharpest.is_none_or(|(_, most)| place.curvature > most) {
            sharpest = Some((place.at, place.curvature));
        }
    }
    let names = [("Posts at the sharpest bends", Look::Red), ("Posts where it bends least", Look::Blue)];
    for ((name, look), list) in names.into_iter().chain([("Posts at turning points", Look::White)]).zip(&posts) {
        stage.show(name, look, together(list)?)?;
    }
    // The same turning points from the side to which the road turns, looked at in many places.
    let turns = |t: f64| {
        let d = road.curve.derivatives(t);
        d[1].cross(d[2]).z > 0.0
    };
    let many: Vec<bool> = (0..4000).map(|k| turns(start + (end - start) * f64::from(k) / 4000.0)).collect();
    let changes = many.windows(2).filter(|pair| pair[0] != pair[1]).count();
    stage.proof("Turning points", posts[2].len() as f64, "", changes as f64);

    stage.step("Tightest circle", "The circle that fits the road at its sharpest place, 3 mm above it.");
    let (t, curvature) = sharpest.ok_or_else(|| Error::broken("the road has no bend"))?;
    let bend = road.curve.bend(t)?;
    let centre = bend.centre().ok_or_else(|| Error::broken("the road is straight"))?;
    let frame = Frame { origin: centre + Vec3::Z * 4.0, ..Frame::WORLD };
    let ring = Segment { curve: Curve::Circle { frame, radius: 1.0 / curvature }, start: 0.0, end: TAU };
    let body = wires(&mut stage.shapes, [&ring], 2.0)?;
    stage.mark("Circle of the sharpest bend", body)?;
    let body = rod(&mut stage.shapes, frame.origin, bend.point + Vec3::Z * 4.0, 1.0)?;
    stage.mark("Its radius", body)?;
    // A second way at a place between two knots: the circle through three places close together.
    let t = start + (end - start) * 0.37;
    let near = 0.02;
    let [a, b, c] = [t - near, t, t + near].map(|t| road.curve.point(t));
    let through = (b - a).length() * (c - b).length() * (c - a).length() / (2.0 * (b - a).cross(c - a).length());
    stage.proof("Radius of the bend at 37 % of the road", 1.0 / road.curve.bend(t)?.curvature, "mm", through);
    stage.note("Radius of the sharpest bend", 1.0 / curvature, "mm");
    Ok(())
}
