// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A truss bridge: both side walls are cut from plate after a sketch of straight lines, and rods follow lines in space.

use crate::draw::{self, block, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Vec3,
    curve::Segment,
    edge::{Radius, Rounding, fillet},
    join, measure,
    sketch::{
        Drawing, areas,
        shapes::{line, line_by_middle},
    },
    solid::{Extrude, extrude, sphere},
    topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "truss_bridge",
    name: "Truss bridge",
    about: "A model bridge. Each side wall is a plate cut along straight lines: the outline and a row of triangular \
            windows. The rods on top follow lines that leave the plane of the side wall, and each cross beam below \
            the road is a line drawn from its middle.",
    look_at: "The wires above the bridge are the sketch of one side wall: every edge of the wall is one of these lines. \
              Change the number of bays and the whole bridge follows.",
    variants: &["between two points", "in space, off the plane", "by its middle and one end"],
    settings: &[
        Setting::count("bays", "Bays of the bridge", 4, 3, 6),
        Setting::length("height", "Height between the chord lines", 56.0, 42.0, 68.0),
        Setting::length("bar", "Width of every bar", 7.0, 5.0, 8.0),
        Setting::length("corner", "Radius of the window corners", 3.0, 1.0, 4.0),
        Setting::length("width", "Width of the bridge", 68.0, 52.0, 90.0),
    ],
    build,
};

/// Length of the bottom chord line, and the thickness of a side wall.
const LENGTH: f64 = 240.0;
const PLATE: f64 = 5.0;
/// Radius of a bracing rod and of the ball where rods meet.
const ROD: f64 = 1.8;
const BALL: f64 = 3.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bays, height) = (values.count("bays")?, values.number("height")?);
    let (bar, corner) = (values.number("bar")?, values.number("corner")?);
    let width = values.number("width")?;
    let (pitch, half) = (LENGTH / f64::from(bays), bar / 2.0);
    // The sketch of a side wall: x along the bridge, y up, and z out of its plane, across the bridge.
    let frame = Frame::new(Vec3::new(-LENGTH / 2.0, 0.0, 0.0), -Vec3::Y, Vec3::X)
        .ok_or_else(|| Error::broken("no frame for the side wall"))?;
    let flat = |x: f64, y: f64| Vec3::new(x, y, 0.0);

    stage.step(
        "Sketch of a side wall",
        format!("Straight lines between two points: the outline, and {} triangles for the windows.", 2 * bays - 1),
    );
    let mut wall = Drawing::default();
    // The outline runs half a bar outside of the chord lines.
    let leg = (pitch / 2.0).hypot(height);
    let out = |y: f64| pitch / 2.0 * y / height - half * leg / height;
    let outline = [
        flat(out(-half), -half),
        flat(LENGTH - out(-half), -half),
        flat(LENGTH - out(height + half), height + half),
        flat(out(height + half), height + half),
    ];
    for i in 0..4 {
        line(&mut wall, outline[i], outline[(i + 1) % 4])?;
    }
    // The windows: the triangles between the chord lines, drawn in by half a bar towards their middles.
    let inner = pitch * height / 2.0 / (pitch / 2.0 + leg);
    let shrink = (inner - half) / inner;
    let mut window = |a: Vec3, b: Vec3, c: Vec3| -> Result<()> {
        let middle = (a * (b - c).length() + b * (c - a).length() + c * (a - b).length())
            / ((b - c).length() + (c - a).length() + (a - b).length());
        let [a, b, c] = [a, b, c].map(|p| middle + (p - middle) * shrink);
        line(&mut wall, a, b)?;
        line(&mut wall, b, c)?;
        line(&mut wall, c, a)?;
        Ok(())
    };
    for i in 0..bays {
        let x = f64::from(i) * pitch;
        window(flat(x, 0.0), flat(x + pitch, 0.0), flat(x + pitch / 2.0, height))?;
        if i + 1 < bays {
            window(flat(x + pitch / 2.0, height), flat(x + pitch, 0.0), flat(x + pitch * 1.5, height))?;
        }
    }
    let above = Frame { origin: frame.origin + Vec3::Z * (height + 45.0), ..frame };
    let seen: Vec<_> = (0..wall.curves.len() as u32)
        .map(|n| wall.segment(n).and_then(|piece| placed(&above, &piece)))
        .collect::<Result<_>>()?;
    let seen = wires(&mut stage.shapes, &seen, 1.8)?;
    stage.mark("Lines of the sketch", seen)?;

    stage.step("Cut the near wall", format!("The area between the lines, {PLATE} mm thick."));
    let found = areas(&wall)?;
    let plate = found.iter().max_by_key(|a| a.borders.len()).ok_or_else(|| Error::broken("no area"))?;
    let near = Extrude {
        place: frame,
        borders: &plate.borders,
        start: width / 2.0 - PLATE / 2.0,
        end: width / 2.0 + PLATE / 2.0,
        taper: [0.0; 2],
        solid: true,
    };
    let sharp = extrude(&mut stage.shapes, &near)?;
    stage.show("Near wall", Look::Red, sharp.clone())?;

    stage.step(
        "Round the windows",
        format!("Every corner of a window gets a radius of {corner} mm, as a mill leaves it."),
    );
    let rounded = round_windows(stage, &sharp, &frame, [-half, height + half], corner)?;
    stage.change("Near wall", rounded.clone())?;
    // The area of the outline less the areas of the triangles, less what the round corners add to the windows.
    let around = (LENGTH - out(-half) - out(-half) + LENGTH - out(height + half) - out(height + half)) / 2.0;
    let base = (2.0 * height / pitch).atan();
    let lost = |angle: f64| corner * corner * (1.0 / (angle / 2.0).tan() - (PI - angle) / 2.0);
    let window = shrink * shrink * pitch * height / 2.0 - 2.0 * lost(base) - lost(PI - 2.0 * base);
    let size = around * (height + bar) - f64::from(2 * bays - 1) * window;
    stage.proof("Volume of a side wall", measure(&stage.shapes, &rounded)?.volume, "mm³", size * PLATE);

    stage.step("Far wall", "The same sketch on the other side of the bridge.");
    let far = Extrude { start: -near.end, end: -near.start, ..near };
    let far = extrude(&mut stage.shapes, &far)?;
    let far = round_windows(stage, &far, &frame, [-half, height + half], corner)?;
    stage.show("Far wall", Look::Red, far)?;

    stage.step(
        "Cross beams",
        "Each beam is a line drawn from its middle, under the road, to its end at the near wall. It starts as far on \
         the other side.",
    );
    let inside = width / 2.0 - PLATE / 2.0;
    let mut beams = Drawing::default();
    let mut bodies = Vec::new();
    for i in 0..=bays {
        let x = f64::from(i) * pitch;
        let number = line_by_middle(&mut beams, flat(x, 0.0), Vec3::new(x, 0.0, inside))?;
        let piece = placed(&frame, &beams.segment(number)?)?;
        let (a, b) = (piece.start_point(), piece.end_point());
        stage.proof(format!("Length of beam {}", i + 1), (b - a).length(), "mm", 2.0 * inside);
        let side = Vec3::new(3.0, 0.0, 2.5);
        bodies.push(block(&mut stage.shapes, b - side, a + side)?);
    }
    stage.show("Cross beams", Look::Steel, together(&bodies)?)?;

    stage.step("Road", "Wooden planks lie across the beams, between the two walls.");
    let count = 30;
    let step = LENGTH / f64::from(count);
    let planks: Vec<Body> = (0..count)
        .map(|i| {
            let x = -LENGTH / 2.0 + f64::from(i) * step;
            block(&mut stage.shapes, Vec3::new(x + 0.6, -inside, 2.5), Vec3::new(x + step - 0.6, inside, 4.5))
        })
        .collect::<Result<_>>()?;
    stage.show("Road", Look::Wood, together(&planks)?)?;

    stage.step(
        "Bracing",
        "Rods tie the two walls together. Their lines run through space: out of the plane of the side wall.",
    );
    let top = height + half + BALL;
    let mut space = Drawing::default();
    let node = |i: u32, side: f64| Vec3::new((f64::from(i) + 0.5) * pitch, top, side * width / 2.0);
    for i in 0..bays {
        line(&mut space, node(i, -1.0), node(i, 1.0))?;
    }
    for i in 0..bays - 1 {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let number = line(&mut space, node(i, side), node(i + 1, -side))?;
        stage.proof(format!("Length of diagonal {}", i + 1), space.segment(number)?.length(), "mm", pitch.hypot(width));
    }
    let mut pieces = Vec::new();
    for number in 0..space.curves.len() as u32 {
        let piece = placed(&frame, &space.segment(number)?)?;
        pieces.push(rod(&mut stage.shapes, piece.start_point(), piece.end_point(), ROD)?);
    }
    for i in 0..bays {
        for side in [-1.0, 1.0] {
            pieces.push(sphere(&mut stage.shapes, frame.point(node(i, side)), BALL)?);
        }
    }
    let braces = join(&stage.shapes, &pieces.iter().collect::<Vec<_>>())?;
    stage.show("Bracing", Look::Steel, braces)?;

    stage.step("Piers", "Two stone piers carry the ends of the walls.");
    let mut piers = Vec::new();
    for x in [-LENGTH / 2.0, LENGTH / 2.0] {
        let low = Vec3::new(x - 14.0, -width / 2.0 - 7.0, -half - 26.0);
        piers.push(block(&mut stage.shapes, low, Vec3::new(x + 14.0, width / 2.0 + 7.0, -half))?);
    }
    stage.show("Piers", Look::Grey, together(&piers)?)
}

/// Rounds the edges that run through the plate, but for the four corners of its outline, which lie at the two heights.
fn round_windows(stage: &mut Stage, body: &Body, frame: &Frame, outline: [f64; 2], radius: f64) -> Result<Body> {
    let faces = topology(&stage.shapes, body)?;
    let through = |number: &u32| {
        let piece = &faces.edges[*number as usize].curve;
        let (a, b) = (frame.local(piece.start_point()), frame.local(piece.end_point()));
        (b.z - a.z).abs() > PLATE - 0.01 && outline.iter().all(|y| (a.y - y).abs() > 0.01)
    };
    let edges: Vec<u32> = (0..faces.edges.len() as u32).filter(through).collect();
    let rounding = Rounding { edges, radius: Radius::Constant(radius), smooth: false };
    fillet(&mut stage.shapes, body, &faces, &[rounding], true)
}

/// A line of a sketch where it lies in space.
fn placed(frame: &Frame, piece: &Segment) -> Result<Segment> {
    draw::line(frame.point(piece.start_point()), frame.point(piece.end_point()))
}
