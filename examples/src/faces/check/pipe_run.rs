// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A crossover over three hydraulic lines: with too low a jump it runs through one of them.

use super::lamp::lamp;
use crate::draw::{block, dots, line, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, SelfCrossing, Shapes, Vec3, crosses_itself,
    curve::{Curve, Segment},
    cut, moved,
    solid::{PathCorners, Pipe, PipeSection, pipe},
    topology,
    view::crossings,
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "pipe_run",
    name: "Crossover over three hydraulic lines",
    about: "A crossover jumps over three hydraulic lines. All four are one body, as a file brings them, and every face \
            of it is sound by itself. The check finds where the body goes through itself, and where it only touches.",
    look_at: "The jump over the first line is high enough. Over the second one the pipes just touch: that is allowed. \
              Through the third one, now clear, the crossover runs: the red curve is the crossing, also \
              lifted out of the pipes, the yellow ball the place that the check names. Change the jumps and watch the lamps.",
    variants: &["a body that crosses itself"],
    settings: &[
        Setting::length("first", "Jump over the first line", 17.0, 5.0, 18.0),
        Setting::length("second", "Jump over the second line", 12.0, 5.0, 18.0),
        Setting::length("third", "Jump over the third line", 7.0, 5.0, 18.0),
        Setting::length("thick", "Diameter of all pipes", 12.0, 9.0, 13.0),
    ],
    build,
};

/// From line to line, half their length, the top of the plate below their middle, and the bends of the crossover.
const APART: f64 = 84.0;
const HALF: f64 = 52.0;
const PLATE: f64 = -20.0;
const BEND: f64 = 12.0;
/// How far above the pipes the copy of a crossing stands.
const LIFTED: f64 = 42.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let radius = values.number("thick")? / 2.0;
    let jumps = [values.number("first")?, values.number("second")?, values.number("third")?];
    let middles = [-APART, 0.0, APART];

    stage.step("Plate", "The plate of the machine with two saddles for each line.");
    let plate = block(&mut stage.shapes, Vec3::new(-140.0, -66.0, PLATE - 6.0), Vec3::new(140.0, 66.0, PLATE))?;
    stage.show("Plate", Look::Grey, plate)?;
    let mut saddles = Vec::new();
    for (x, y) in middles.iter().flat_map(|&x| [(x, -36.0), (x, 36.0)]) {
        let foot = block(&mut stage.shapes, Vec3::new(x - 10.0, y - 6.0, PLATE), Vec3::new(x + 10.0, y + 6.0, 0.0))?;
        let seat = rod(&mut stage.shapes, Vec3::new(x, y - 9.0, 0.0), Vec3::new(x, y + 9.0, 0.0), radius)?;
        saddles.push(cut(&stage.shapes, &foot, &[&seat])?);
    }
    stage.show("Saddles", Look::Black, together(&saddles)?)?;

    stage.step("Lines", "Three lines side by side, and the crossover that jumps over each of them.");
    let mut lines = Vec::new();
    for x in middles {
        lines.push(rod(&mut stage.shapes, Vec3::new(x, -HALF, 0.0), Vec3::new(x, HALF, 0.0), radius)?);
    }
    let path = crossover(jumps, middles, 1.4 * radius)?;
    let over = Pipe {
        path: &path,
        section: PipeSection::Round,
        size: 2.0 * radius,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    let over = pipe(&mut stage.shapes, &over)?;
    stage.show("Crossover", Look::Copper, over.clone())?;

    stage.step("Check", "All pipes are one body. The check names every line on which it crosses itself, with a place.");
    let mut parts = lines.clone();
    parts.push(over.clone());
    let found = crosses_itself(&stage.shapes, &together(&parts)?)?;
    let mut red = 0;
    for (i, (x, jump)) in middles.into_iter().zip(jumps).enumerate() {
        // The answer of the kernel decides about the lamp, not the setting
        let own: Vec<&SelfCrossing> = found.iter().filter(|line| (line.at.x - x).abs() < APART / 2.0).collect();
        let name = format!("Line {}", i + 1);
        // A line that the crossover runs through is clear, so that one sees the curve in it
        let look = if own.is_empty() { Look::Steel } else { Look::Clear };
        stage.show(&name, look, lines[i].clone())?;
        lamp(stage, &name, Vec3::new(x + 26.0, -46.0, PLATE), 5.0, own.is_empty())?;
        let exact = if jump < 2.0 * radius { round(radius, jump) } else { 0.0 };
        stage.note(
            format!("{name}: length of the crossing"),
            own.iter().fold(0.0, |sum, line| sum + line.length),
            "mm",
        );
        if own.is_empty() {
            continue;
        }
        red += 1;
        let curve = crossing(&stage.shapes, &lines[i], &over)?;
        stage.proof(format!("{name}: length of the exact curve"), curve.iter().map(Segment::length).sum(), "mm", exact);
        let drawn = wires(&mut stage.shapes, &curve, 2.4)?;
        // The curve lies between the pipes, so it is also shown lifted out of them
        let up = Matrix { origin: Vec3::Z * LIFTED, ..Matrix::IDENTITY };
        let copy = moved(&mut stage.shapes, &drawn, &up)?;
        stage.show(format!("{name}: where it crosses"), Look::Red, drawn)?;
        stage.show(format!("{name}: the crossing, lifted out"), Look::Red, copy)?;
        let places: Vec<Vec3> = own.iter().map(|line| line.at).collect();
        let guide = rod(&mut stage.shapes, places[0], places[0] + Vec3::Z * LIFTED, 0.5)?;
        stage.show(format!("{name}: way of the copy"), Look::Yellow, guide)?;
        let places = dots(&mut stage.shapes, &places, 6.0)?;
        stage.show(format!("{name}: named place"), Look::Yellow, places)?;
    }
    let low = jumps.iter().filter(|&&jump| jump < 2.0 * radius).count();
    stage.proof("Lines that the crossover runs through", f64::from(red), "", low as f64);
    Ok(())
}

/// The middle of the crossover: level at the height of the lines, and over each of them as high as its jump.
fn crossover(jumps: [f64; 3], middles: [f64; 3], flat: f64) -> Result<Vec<Segment>> {
    let mut path = Vec::new();
    let mut from = Vec3::new(-132.0, 0.0, 0.0);
    for (x, jump) in middles.into_iter().zip(jumps) {
        // Two arcs that bend to different sides make one ramp
        let angle = (1.0 - jump / (2.0 * BEND)).acos();
        let run = 2.0 * BEND * angle.sin();
        let bend = |centre: Vec3, start: f64, turn: f64| {
            let frame = Frame { origin: centre, x: Vec3::X, y: Vec3::Z * turn, z: -Vec3::Y * turn };
            Segment { curve: Curve::Circle { frame, radius: BEND }, start, end: start + angle }
        };
        let foot = Vec3::new(x - flat - run, 0.0, 0.0);
        let top = Vec3::new(x - flat, 0.0, jump);
        path.push(line(from, foot)?);
        path.push(bend(foot + Vec3::Z * BEND, -FRAC_PI_2, 1.0));
        path.push(bend(top - Vec3::Z * BEND, -FRAC_PI_2 - angle, -1.0));
        path.push(line(top, top + Vec3::X * (2.0 * flat))?);
        path.push(bend(top + Vec3::X * (2.0 * flat) - Vec3::Z * BEND, -FRAC_PI_2, -1.0));
        path.push(bend(foot + Vec3::X * (2.0 * (flat + run)) + Vec3::Z * BEND, -FRAC_PI_2 - angle, 1.0));
        from = foot + Vec3::X * (2.0 * (flat + run));
    }
    path.push(line(from, Vec3::new(132.0, 0.0, 0.0))?);
    Ok(path)
}

/// The exact curve in which two pipes cross.
fn crossing(shapes: &Shapes, one: &Body, two: &Body) -> Result<Vec<Segment>> {
    let own = [topology(shapes, one)?, topology(shapes, two)?];
    let found = crossings(shapes, (one, &own[0]), (two, &own[1]))?;
    let curves: Vec<Segment> = found.wires.into_iter().flat_map(|wire| wire.pieces).map(|piece| piece.curve).collect();
    if curves.is_empty() { Err(Error::broken("two pipes that cross without a curve")) } else { Ok(curves) }
}

/// The length of the curve in which two pipes of the same radius cross at a right angle, their middles `apart`. It has
/// four equal quarters. In each the height over the middle between them runs once down, x grows from 0 and y sinks to 0.
fn round(radius: f64, apart: f64) -> f64 {
    const STEPS: u32 = 4000;
    let reach = radius - apart / 2.0;
    let place = |k: u32| {
        let half = f64::from(k) / f64::from(STEPS) * FRAC_PI_2;
        let height = reach * (2.0 * half).cos();
        let side = |up: f64| (2.0 * reach * (radius + apart / 2.0 + up)).sqrt();
        Vec3::new(half.sin() * side(height), half.cos() * side(-height), height)
    };
    4.0 * (0..STEPS).map(|k| (place(k + 1) - place(k)).length()).sum::<f64>()
}
