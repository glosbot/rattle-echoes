// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A welding positioner: a drum with two branch pipes turns on four rollers.

use crate::draw::{block, circle, dots, raise, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{
        Segment,
        crossing::{Area, Borders, Touch, surfaces},
    },
    solid::sphere,
    surface::Surface,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "drum_on_rollers",
    name: "Drum on rollers, ready for welding",
    about: "A drum lies on four rollers. Two branch pipes are to be welded on: the seam of each is the line where the \
            two cylinders cross. The rollers only touch the drum, each along a straight line, and the ball of a dial \
            gauge touches it in one point. Rollers and ball are clear, so that one sees those places.",
    look_at: "The yellow seams are the crossing lines; lean the tall pipe and its seam stretches. The orange lines and \
              the dot are the places of touching, found as such and not as crossings.",
    variants: &["two surfaces, also where they only touch"],
    settings: &[
        Setting::angle("lean", "Lean of the tall pipe", 25.0, 0.0, 35.0),
        Setting::length("pipe", "Radius of the tall pipe", 27.0, 18.0, 34.0),
        Setting::length("spread", "Half the width between the rollers", 64.0, 50.0, 72.0),
    ],
    build,
};

/// Radius and length of the drum, height of its axis, and radius of a roller.
const DRUM: f64 = 62.0;
const LONG: f64 = 260.0;
const AXIS: f64 = 120.0;
const ROLLER: f64 = 22.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lean, pipe) = (values.angle("lean")?, values.number("pipe")?);
    let spread = values.number("spread")?;
    let cylinder = |origin: Vec3, axis: Vec3, radius: f64, from: f64, to: f64| -> Result<Area> {
        let side = if axis.x.abs() > 0.9 { Vec3::Y } else { Vec3::X };
        let frame = Frame::new(origin, axis, side).ok_or_else(|| Error::broken("a cylinder without an axis"))?;
        let surface = Surface::Cylinder { frame, radius };
        Ok(Area { surface, borders: Borders::Window([-PI, PI, from, to]) })
    };
    let axis = Vec3::Z * AXIS;

    stage.step("Drum", "A closed cylinder of 124 mm, 260 mm long, lying level.");
    let drum = cylinder(axis, Vec3::X, DRUM, -LONG / 2.0, LONG / 2.0)?;
    let ends = [axis - Vec3::X * (LONG / 2.0), axis + Vec3::X * (LONG / 2.0)];
    let body = rod(&mut stage.shapes, ends[0], ends[1], DRUM)?;
    stage.show("Drum", Look::Steel, body)?;

    stage.step("Rollers", "Four rollers, so far down that they just reach the drum, on a base with bearing blocks.");
    let down = ((DRUM + ROLLER).powi(2) - spread * spread).sqrt();
    let base = AXIS - down - ROLLER - 8.0;
    let low = Vec3::new(-140.0, -spread - 32.0, base - 12.0);
    let body = block(&mut stage.shapes, low, Vec3::new(140.0, spread + 32.0, base))?;
    stage.show("Base", Look::Grey, body)?;
    let mut lines = Vec::new();
    for (number, (x, y)) in [(-85.0, -spread), (85.0, -spread), (-85.0, spread), (85.0, spread)].into_iter().enumerate()
    {
        let centre = Vec3::new(x, y, AXIS - down);
        let [from, to] = [centre - Vec3::X * 20.0, centre + Vec3::X * 20.0];
        let body = rod(&mut stage.shapes, from, to, ROLLER)?;
        stage.show(format!("Roller {}", number + 1), Look::Clear, body)?;
        let body = rod(&mut stage.shapes, centre - Vec3::X * 28.0, centre + Vec3::X * 28.0, 6.0)?;
        stage.show(format!("Axle {}", number + 1), Look::Steel, body)?;
        let blocks = [-28.0, 20.0].map(|off| {
            let corner = Vec3::new(x + off, y - 8.0, base);
            block(&mut stage.shapes, corner, corner + Vec3::new(8.0, 16.0, AXIS - down - base + 6.0))
        });
        let blocks = blocks.into_iter().collect::<Result<Vec<_>>>()?;
        stage.show(format!("Bearings {}", number + 1), Look::Red, together(&blocks)?)?;
        let roller = cylinder(centre, Vec3::X, ROLLER, -20.0, 20.0)?;
        let found = surfaces(&drum, &roller, 1e-4).map_err(Error::refused)?;
        let [Touch::Curve { segment, .. }] = &found.touches[..] else {
            return Err(Error::broken("a roller does not touch the drum along one line"));
        };
        lines.push(segment.clone());
    }

    stage.step("Branch pipes", "Two pipes that go through the wall of the drum, one of them leaning along it.");
    let mut seams: Vec<Segment> = Vec::new();
    let tall = Vec3::new(lean.sin(), 0.0, lean.cos());
    let front = Vec3::new(0.0, -0.8, 0.6);
    let pipes = [
        ("Tall pipe", Vec3::new(30.0, 0.0, AXIS), tall, pipe, 125.0),
        ("Side pipe", Vec3::new(-75.0, 0.0, AXIS), front, 20.0, 100.0),
    ];
    for (name, origin, way, radius, length) in pipes {
        let end = Frame::new(origin, way, Vec3::Y).ok_or_else(|| Error::broken("a pipe without an axis"))?;
        let ring = [circle(Vec3::ZERO, radius), round_hole(Vec3::ZERO, radius - 3.0)];
        let body = raise(&mut stage.shapes, &end, &ring, length)?;
        stage.show(name, Look::Aluminium, body)?;
        let branch = cylinder(origin, way, radius, 0.0, length)?;
        let found = surfaces(&drum, &branch, 1e-4).map_err(Error::refused)?;
        let [seam] = &found.lines[..] else { return Err(Error::broken("a pipe without one seam")) };
        // Every place of the seam has the right distance from both axes.
        let (mut from_drum, mut from_pipe) = (0.0, 0.0);
        for k in 0..100 {
            let t = seam.segment.start + (seam.segment.end - seam.segment.start) * f64::from(k) / 100.0;
            let p = seam.segment.curve.point(t);
            from_drum += (p - axis).cross(Vec3::X).length() / 100.0;
            from_pipe += (p - origin).cross(way).length() / 100.0;
        }
        stage.proof(format!("{name}: seam from the axis of the drum"), from_drum, "mm", DRUM);
        stage.proof(format!("{name}: seam from the axis of the pipe"), from_pipe, "mm", radius);
        seams.push(seam.segment.clone());
    }
    let body = wires(&mut stage.shapes, &seams, 6.0)?;
    stage.show("Weld seams", Look::Yellow, body)?;

    stage.step("Dial gauge", "Its ball rests on top of the drum and follows it while it turns.");
    let ball = axis + Vec3::new(-25.0, 0.0, DRUM + 9.0);
    let body = sphere(&mut stage.shapes, ball, 9.0)?;
    stage.show("Gauge ball", Look::Clear, body)?;
    let body = rod(&mut stage.shapes, ball + Vec3::Z * 7.0, ball + Vec3::Z * 34.0, 3.5)?;
    stage.show("Gauge pin", Look::Steel, body)?;
    let body = rod(&mut stage.shapes, ball + Vec3::Z * 34.0, ball + Vec3::Z * 50.0, 18.0)?;
    stage.show("Gauge", Look::White, body)?;
    let tip = Surface::Sphere { frame: Frame { origin: ball, ..Frame::WORLD }, radius: 9.0 };
    let tip = Area { surface: tip, borders: Borders::Window([-PI, PI, -PI / 2.0, PI / 2.0]) };
    let found = surfaces(&drum, &tip, 1e-4).map_err(Error::refused)?;
    let [Touch::Point(point)] = found.touches[..] else {
        return Err(Error::broken("the gauge ball does not touch the drum in one point"));
    };
    stage.proof("Point of the gauge from the axis of the drum", (point - axis).cross(Vec3::X).length(), "mm", DRUM);

    stage.step("Places of touching", "The four lines on the rollers and the point under the gauge.");
    let line = &lines[0];
    stage.proof("Length of a touching line", (line.end_point() - line.start_point()).length(), "mm", 40.0);
    stage.proof(
        "Touching line from the axis of the drum",
        (line.start_point() - axis).cross(Vec3::X).length(),
        "mm",
        DRUM,
    );
    let body = wires(&mut stage.shapes, &lines, 7.0)?;
    stage.mark("Lines of touching", body)?;
    let body = dots(&mut stage.shapes, &[point], 10.0)?;
    stage.mark("Point of touching", body)
}
