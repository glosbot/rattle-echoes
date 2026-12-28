// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A drinking bottle with a wavy band and a round label, both thrown square to its wall.

use super::throw::{line, off, places, thrown};
use crate::draw::{rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    cut, join,
    solid::{End, cone, torus},
    surface::Surface,
    view::Throw,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "bottle",
    name: "Drinking bottle with a wavy band",
    about: "A wavy band and a round label shall go onto a round bottle. They are drawn around and before it and thrown \
            square to the wall: every point moves straight towards the axis, along the line that stands upright on the \
            surface, and stays at its height.",
    look_at: "The thin wires are the drawings and the short spokes show the way inwards. The yellow and white lines lie on \
              the wall. Square to a round wall works from both sides, so the label appears again on the back.",
    variants: &["square to the faces"],
    settings: &[
        Setting::count("waves", "Waves around the bottle", 6, 3, 8),
        Setting::length("swing", "How far the band swings up and down", 9.0, 2.0, 14.0),
        Setting::length("label", "Radius of the round label", 19.0, 10.0, 24.0),
    ],
    build,
};

/// Radius of the wall, of the band drawn around it, and the height of its middle.
const WALL: f64 = 32.0;
const AROUND: f64 = 50.0;
const BAND: f64 = 92.0;
/// Where the label is drawn: its middle before the bottle.
const LABEL: Vec3 = Vec3::new(0.0, -62.0, 40.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (waves, swing, label) = (values.count("waves")?, values.number("swing")?, values.number("label")?);

    stage.step("Bottle", "A wall of 64 mm, a shoulder, a neck and a grooved cap.");
    let bottle = bottle(&mut stage.shapes)?;
    stage.show("Bottle", Look::Blue, bottle.clone())?;
    let cap = cap(&mut stage.shapes)?;
    stage.show("Cap", Look::Steel, cap)?;

    stage.step("Drawings", "One wave that runs around the bottle at a distance, and two circles before it.");
    let band = [wave(waves, BAND, swing)];
    let pane = Frame { origin: LABEL, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let circle = |radius: f64| Segment { curve: Curve::Circle { frame: pane, radius }, start: 0.0, end: TAU };
    let rings = vec![circle(label), circle(label * 0.6)];
    let drawn = wires(&mut stage.shapes, band.iter().chain(&rings), 0.8)?;
    stage.mark("Drawings", drawn)?;

    stage.step("Throw", "Each point goes square onto the round wall of the bottle, towards its axis.");
    let wall = |face: &echoes_kernel::Face, _: Vec3| face.centre.z < 110.0 && face.area > 10_000.0;
    let on_band = thrown(&stage.shapes, &bottle, Some(&wall), &band, Throw::Square)?;
    let on_label = thrown(&stage.shapes, &bottle, Some(&wall), &rings, Throw::Square)?;
    let shown = wires(&mut stage.shapes, &on_band, 2.0)?;
    stage.show("Band on the wall", Look::Yellow, shown)?;
    let shown = wires(&mut stage.shapes, &on_label, 2.0)?;
    stage.show("Label on the wall", Look::White, shown)?;
    let inward = |p: Vec3| {
        let out = Vec3::new(p.x, p.y, 0.0) * (WALL / p.x.hypot(p.y));
        Vec3::new(out.x, out.y, p.z)
    };
    let mut spokes = Vec::new();
    for curve in band.iter().chain(&rings) {
        for i in 0..8 {
            let p = curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / 8.0);
            spokes.push(line(p, inward(p))?);
        }
    }
    let shown = wires(&mut stage.shapes, &spokes, 0.4)?;
    stage.mark("Way square to the wall", shown)?;

    // Square to a round wall, a point keeps its height and its direction from the axis.
    let results: Vec<Segment> = on_band.iter().chain(&on_label).cloned().collect();
    let drawings = band.iter().chain(&rings).cloned().collect::<Vec<_>>();
    let worst = places(&drawings).map(|p| off(&results, inward(p))).fold(0.0, f64::max);
    stage.proof("Largest distance of a moved drawing point from the thrown curves", worst, "mm", 0.0);
    let cylinder = Surface::Cylinder { frame: Frame::WORLD, radius: WALL };
    let beside = places(&results).map(|p| cylinder.nearest(p).distance.abs()).fold(0.0, f64::max);
    stage.proof("Largest distance of the thrown curves from the wall", beside, "mm", 0.0);
    stage.note("Length of the band", on_band.iter().map(Segment::length).sum(), "mm");
    stage.note("Length of the label rings", on_label.iter().map(Segment::length).sum(), "mm");
    Ok(())
}

/// A closed smooth curve that swings up and down around the axis, at a distance of about [`AROUND`].
fn wave(waves: u32, height: f64, swing: f64) -> Segment {
    let count = 4 * waves as usize;
    let point = |i: usize| {
        let angle = TAU * (i % count) as f64 / count as f64;
        let up = [1.0, 0.0, -1.0, 0.0][i % 4] * swing / 2.0;
        Vec3::new(AROUND * angle.cos(), AROUND * angle.sin(), height + up)
    };
    let spline = Spline {
        degree: 3,
        knots: (0..count + 7).map(|i| i as f64).collect(),
        points: (0..count + 3).map(point).collect(),
        weights: Vec::new(),
    };
    Segment { curve: Curve::Spline(spline.into()), start: 3.0, end: (count + 3) as f64 }
}

fn bottle(shapes: &mut Shapes) -> Result<Body> {
    let up = |z: f64| Vec3::Z * z;
    let parts = [
        rod(shapes, up(0.0), up(115.0), WALL)?,
        cone(shapes, End { centre: up(115.0), radius: WALL }, End { centre: up(140.0), radius: 13.0 })?,
        rod(shapes, up(139.0), up(154.0), 13.0)?,
        torus(shapes, &Axis { origin: up(146.0), direction: Vec3::Z }, 13.0, 2.0)?,
    ];
    join(shapes, &parts.iter().collect::<Vec<_>>())
}

fn cap(shapes: &mut Shapes) -> Result<Body> {
    let up = |z: f64| Vec3::Z * z;
    let whole = rod(shapes, up(150.0), up(170.0), 17.0)?;
    let mut tools = vec![rod(shapes, up(140.0), up(154.0), 13.0)?];
    for i in 0..18 {
        let (sine, cosine) = (TAU * f64::from(i) / 18.0).sin_cos();
        let out = Vec3::new(17.8 * cosine, 17.8 * sine, 0.0);
        tools.push(rod(shapes, out + up(152.0), out + up(172.0), 1.6)?);
    }
    cut(shapes, &whole, &tools.iter().collect::<Vec<_>>())
}
