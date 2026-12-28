// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A branch pipe welded to a main pipe: the curve in which their walls cross, and the paper wrap that marks it.

use crate::draw::{at, border, line, raise, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    cut,
    face::{FaceKnife, split_face},
    measure, moved, topology,
    view::{Wire, crossings},
};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "pipe_saddle",
    name: "Branch pipe with its cutting template",
    about: "Before a branch is welded to a pipe, its end is cut to fit. The operation finds the curve in which the two \
            walls cross, as an exact curve. Unrolled, it becomes the paper template that a pipe fitter wraps around the \
            branch to mark the cut.",
    look_at: "The orange wire is the crossing curve: once on the main pipe, once on the end of the branch that is \
              lifted off, and once flat on the template. Change the slope, the size or the shift of the branch.",
    variants: &["of two whole bodies, as chains of exact curves"],
    settings: &[
        Setting::length("branch", "Diameter of the branch", 32.0, 22.0, 36.0),
        Setting::angle("slope", "Angle between the pipes", 65.0, 45.0, 90.0),
        Setting::length("shift", "Branch moved off the middle", 5.0, 0.0, 6.0),
        Setting::length("lift", "Distance that the branch is lifted off", 26.0, 10.0, 40.0),
    ],
    build,
};

/// Radius and length of the main pipe, the wall of both pipes, and how far the branch reaches from the middle.
const MAIN: f64 = 26.0;
const LENGTH: f64 = 130.0;
const WALL: f64 = 3.0;
const REACH: f64 = 78.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, slope) = (values.number("branch")? / 2.0, values.angle("slope")?);
    let (shift, lift) = (values.number("shift")?, values.number("lift")?);
    let way = Vec3::new(slope.cos(), 0.0, slope.sin());
    let foot = Vec3::new(0.0, -shift, 0.0);
    let end = Vec3::X * (LENGTH / 2.0);

    stage.step("The two pipes", "First as solid rods: the curve on their walls is the one that counts.");
    let main = rod(&mut stage.shapes, -end, end, MAIN)?;
    let branch = rod(&mut stage.shapes, foot, foot + way * REACH, radius)?;
    stage.tool("Main rod", main.clone())?;
    stage.tool("Branch rod", branch.clone())?;

    stage.step(
        "Crossing curve",
        "The operation crosses the faces of the two bodies and gives one closed chain of curves, where the walls meet.",
    );
    let (one, two) = (topology(&stage.shapes, &main)?, topology(&stage.shapes, &branch)?);
    let found = crossings(&stage.shapes, (&main, &one), (&branch, &two))?;
    let [wire] = &found.wires[..] else { return Err(Error::broken("the pipes cross in one curve")) };
    let curves: Vec<Segment> = wire.pieces.iter().map(|piece| piece.curve.clone()).collect();
    let line = wires(&mut stage.shapes, &curves, 2.2)?;
    stage.mark("Crossing curve", line.clone())?;
    stage.note("Length of the curve", wire.length(), "mm");

    stage.step("Main pipe", "The pipe gets the opening that the branch bore needs.");
    let bore = rod(&mut stage.shapes, -end * 1.1, end * 1.1, MAIN - WALL)?;
    let opening = rod(&mut stage.shapes, foot, foot + way * REACH, radius - WALL)?;
    let pipe = cut(&stage.shapes, &main, &[&bore, &opening])?;
    let pipe = halved(stage, &pipe, foot)?;
    stage.show("Main pipe", Look::Aluminium, pipe)?;

    stage.step("Branch pipe", "Its end is cut along the curve, then lifted off along its own axis to show the saddle.");
    let inner = rod(&mut stage.shapes, foot - way, foot + way * (REACH + 1.0), radius - WALL)?;
    let tube = cut(&stage.shapes, &branch, &[&main, &inner])?;
    let tube = halved(stage, &tube, foot)?;
    let off = Matrix { origin: way * lift, ..Matrix::IDENTITY };
    let tube = moved(&mut stage.shapes, &tube, &off)?;
    stage.show("Branch pipe", Look::Blue, tube)?;
    let copy = moved(&mut stage.shapes, &line, &off)?;
    stage.mark("Curve on the branch end", copy)?;

    stage.step(
        "Template",
        "The wall of the branch unrolled flat: the way around it is the width, the height of the curve is the lower edge.",
    );
    let flat = unrolled(wire, foot, way, 40);
    let top = flat.iter().fold(0.0f64, |top, p| top.max(p.y)) + 12.0;
    let low = flat.iter().fold(f64::MAX, |low, p| low.min(p.y));
    let finely = unrolled(wire, foot, way, 4000);
    let length = finely.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum::<f64>();
    stage.proof("Length of the curve on the template", length, "mm", wire.length());
    template(stage, &flat, top, Vec3::new(LENGTH / 2.0 + 26.0 + PI * radius, -MAIN, -MAIN - low))
}

/// The same pipe with its faces divided by the plane through both axes, as two welded half shells would be.
fn halved(stage: &mut Stage, body: &Body, foot: Vec3) -> Result<Body> {
    let plane = Frame { origin: foot, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let faces = topology(&stage.shapes, body)?;
    split_face(&mut stage.shapes, body, &faces, &[], FaceKnife::Plane(&plane))
}

/// The points of the closed curve on the unrolled branch: x is the way around it from the first point, y the height
/// along its axis.
fn unrolled(wire: &Wire, foot: Vec3, way: Vec3, steps: u32) -> Vec<Vec3> {
    let side = Vec3::Y;
    let other = way.cross(side);
    let flat = |p: Vec3| {
        let along = (p - foot).dot(way);
        let out = p - foot - way * along;
        (out.dot(other).atan2(out.dot(side)), along, out.length())
    };
    let mut found: Vec<Vec3> = Vec::new();
    let mut angle = 0.0;
    for piece in &wire.pieces {
        let curve = &piece.curve;
        let first = u32::from(!found.is_empty());
        for step in first..=steps {
            let t = curve.start + (curve.end - curve.start) * f64::from(step) / f64::from(steps);
            let (turn, height, radius) = flat(curve.curve.point(t));
            angle = if found.is_empty() { turn } else { angle + (turn - angle + PI).rem_euclid(TAU) - PI };
            found.push(Vec3::new(angle * radius, height, 0.0));
        }
    }
    // From left to right, around the middle
    if found.first().zip(found.last()).is_some_and(|(a, b)| a.x > b.x) {
        found.reverse();
    }
    let middle = found.first().zip(found.last()).map_or(0.0, |(a, b)| (a.x + b.x) / 2.0);
    found.iter_mut().for_each(|p| p.x -= middle);
    found
}

/// The paper, standing upright: below it follows the curve, above it is straight.
fn template(stage: &mut Stage, curve: &[Vec3], top: f64, place: Vec3) -> Result<()> {
    let spline = Spline::fitted(curve, false, [None, None]).map_err(Error::refused)?;
    let (start, end) = spline.domain();
    let edge = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
    let (first, last) = (edge.start_point(), edge.end_point());
    let (left, right) = (at(first.x, top), at(last.x, top));
    let outline = border([edge.clone(), line(last, right)?, line(right, left)?, line(left, first)?]);
    let upright = Frame { origin: place, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let paper = raise(&mut stage.shapes, &upright, &[outline], 1.0)?;
    let size = measure(&stage.shapes, &paper)?;
    stage.note("Height of the template", size.high.z - size.low.z, "mm");
    stage.show("Template", Look::White, paper)?;
    let drawn = wires(&mut stage.shapes, [&edge], 1.8)?;
    let to_paper = Matrix { x: upright.x, y: upright.y, z: upright.z, origin: place - Vec3::Y };
    let drawn = moved(&mut stage.shapes, &drawn, &to_paper)?;
    stage.mark("Curve on the template", drawn)
}
