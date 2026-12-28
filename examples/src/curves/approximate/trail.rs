// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A walking trail on a relief map: recorded positions, and a curve with few points inside a tolerance tube.

use super::whole;
use crate::draw::{block, circle, dots, level, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    curve::Spline,
    examine,
    solid::{self, End, PathCorners, Pipe, PipeSection, cone, pipe},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "trail",
    name: "Trail map from recorded positions",
    about: "A receiver recorded positions along a walking trail, and the curve through all of them has a control point \
            for each. A curve with far fewer points is made that stays within the tolerance. The clear tube around it \
            has the tolerance as radius, so every recorded position lies inside.",
    look_at: "The blue dots are the recorded positions, the black line is the lean curve, the clear tube is how far it \
              may be off. The pins are its control points. Widen the tolerance and pins disappear.",
    variants: &["curve or surface with fewer points, within a tolerance"],
    settings: &[
        Setting::length("tolerance", "Tolerance", 3.0, 2.0, 4.0),
        Setting::count("positions", "Recorded positions", 36, 30, 42),
    ],
    build,
};

/// The height of the trail above the map.
const UP: f64 = 9.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (tolerance, count) = (values.number("tolerance")?, values.count("positions")?);

    stage.step("Recording", format!("{count} positions, each a little beside the trail."));
    let points: Vec<Vec3> = (0..count)
        .map(|number| {
            let s = f64::from(number) / f64::from(count - 1);
            // Two long bends with a smaller one on them, and the slip of the receiver.
            let x = 170.0 * s - 85.0;
            let y = 24.0 * (2.0 * PI * s).sin() + 4.0 * (4.0 * PI * s).sin();
            let slip = (f64::from(number) * 78.233).sin() * 43758.5453;
            Vec3::new(x, y + 1.4 * (slip - slip.floor()) - 0.7, UP)
        })
        .collect();
    let marks = dots(&mut stage.shapes, &points, 3.4)?;
    stage.show("Recorded positions", Look::Blue, marks)?;

    stage.step("Curve through all", "It passes every position and copies every slip.");
    let dense = Spline::through(&points, None, None).map_err(Error::refused)?;
    let line = whole(dense.clone());
    let line = wires(&mut stage.shapes, [&line], 1.0)?;
    stage.before("Curve through all positions", line)?;

    stage.step("Fewer points", format!("A curve with few points that stays within {tolerance} mm of it."));
    let lean = dense.simpler(tolerance)?;
    let line = whole(lean.clone());
    let trail = wires(&mut stage.shapes, [&line], 1.4)?;
    stage.show("Trail", Look::Black, trail)?;

    stage.step("Tolerance tube", "A round tube along the lean curve with the tolerance as its radius.");
    let tube = Pipe {
        path: std::slice::from_ref(&line),
        section: PipeSection::Round,
        size: 2.0 * tolerance,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    let tube = pipe(&mut stage.shapes, &tube)?;
    let volume = examine(&stage.shapes, &tube)?.1?.volume;
    stage.show("Tolerance tube", Look::Clear, tube)?;

    stage.step("Control points", "Each control point of the lean curve gets a pin.");
    let mut pins = Vec::new();
    for point in &lean.points {
        let top = Vec3::new(point.x, point.y, UP + 10.0);
        pins.push(rod(&mut stage.shapes, Vec3::new(point.x, point.y, 0.2), top - Vec3::Z * 1.9, 0.4)?);
        pins.push(solid::sphere(&mut stage.shapes, top, 1.6)?);
    }
    stage.mark("Pins", together(&pins)?)?;

    stage.step("Map", "A plate with a lake, fir trees and a hut at the far end.");
    let map = block(&mut stage.shapes, Vec3::new(-105.0, -55.0, -7.0), Vec3::new(110.0, 55.0, 0.0))?;
    stage.show("Map", Look::White, map)?;
    let lake = raise(&mut stage.shapes, &level(0.1), &[circle(Vec3::new(42.0, 24.0, 0.0), 19.0)], 1.5)?;
    stage.show("Lake", Look::Blue, lake)?;
    let (mut trunks, mut crowns) = (Vec::new(), Vec::new());
    let firs =
        [(-75.0, -22.0), (-58.0, -35.0), (-38.0, -24.0), (-22.0, -40.0), (78.0, 36.0), (92.0, 24.0), (-95.0, 36.0)];
    for (x, y) in firs {
        let foot = Vec3::new(x, y, 0.1);
        trunks.push(rod(&mut stage.shapes, foot, foot + Vec3::Z * 5.0, 1.8)?);
        let low = End { centre: foot + Vec3::Z * 5.1, radius: 7.0 };
        crowns.push(cone(&mut stage.shapes, low, End { centre: foot + Vec3::Z * 22.0, radius: 0.0 })?);
    }
    stage.show("Trunks", Look::Wood, together(&trunks)?)?;
    stage.show("Fir trees", Look::Green, together(&crowns)?)?;
    let hut = block(&mut stage.shapes, Vec3::new(92.0, -6.0, 0.1), Vec3::new(106.0, 8.0, 10.0))?;
    stage.show("Hut", Look::Wood, hut)?;
    let eaves = End { centre: Vec3::new(99.0, 1.0, 10.2), radius: 12.0 };
    let roof = cone(&mut stage.shapes, eaves, End { centre: Vec3::new(99.0, 1.0, 19.0), radius: 0.0 })?;
    stage.show("Hut roof", Look::Red, roof)?;

    stage.note("Control points through all positions", dense.points.len() as f64, "");
    stage.note("Control points of the lean curve", lean.points.len() as f64, "");
    stage.note("Farthest the curve may have moved", dense.most_apart(&lean)?, "mm");
    let far = points.iter().map(|p| (lean.point(lean.nearest(*p)) - *p).length()).fold(0.0, f64::max);
    stage.note("Farthest recorded position from the lean curve", far, "mm");
    // Pappus: the circle of the tube goes along the curve with its centre on it.
    let (start, end) = lean.domain();
    stage.proof("Volume of the tube", volume, "mm³", PI * tolerance * tolerance * lean.length(start, end));
    Ok(())
}
