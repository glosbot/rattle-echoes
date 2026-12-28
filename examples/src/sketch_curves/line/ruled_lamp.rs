// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A table lamp whose shade is made of straight rods: each rod follows one line between two points in space.

use crate::draw::{self, block, circle, level, raise, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Vec3, join,
    sketch::{
        Drawing,
        shapes::{line, line_by_middle},
    },
    solid::{End, cone, sphere},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "ruled_lamp",
    name: "Rod lamp",
    about: "A table lamp with a shade of straight rods between two rings. Each rod is one line of the sketch, from a \
            point on the lower ring to a point further round on the upper one. All rods are straight, and together they \
            form a curved shade with a waist.",
    look_at: "The orange wires beside the lamp are the lines of the sketch. Turn the upper ring further and the waist gets \
              narrower; at a small turn the rods stand nearly upright.",
    variants: &["in space, off the plane", "by its middle and one end"],
    settings: &[
        Setting::angle("turn", "Turn of the upper ring", 90.0, 40.0, 120.0),
        Setting::count("rods", "Rods in each set", 14, 8, 20),
        Setting::length("tall", "Height of the shade", 125.0, 90.0, 150.0),
        Setting::length("bottom", "Radius of the lower ring", 58.0, 50.0, 65.0),
        Setting::length("top", "Radius of the upper ring", 46.0, 42.0, 60.0),
    ],
    build,
};

/// Radius of a rod and of the ball at each end, and how much smaller the inner set of rods is.
const ROD: f64 = 1.4;
const BALL: f64 = 3.0;
const INNER: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turn, rods) = (values.angle("turn")?, values.count("rods")?);
    let (tall, bottom, top) = (values.number("tall")?, values.number("bottom")?, values.number("top")?);
    let on = |radius: f64, angle: f64, z: f64| Vec3::new(radius * angle.cos(), radius * angle.sin(), z);

    stage.step(
        "Lines in space",
        format!("Each line joins two points at two heights: {rods} turn to the left, {rods} to the right, further in."),
    );
    // One drawing for each set of rods: the lines leave the plane of the sketch.
    let mut sets = [Drawing::default(), Drawing::default()];
    for (set, drawing) in sets.iter_mut().enumerate() {
        let (inwards, way) = (INNER * set as f64, 1.0 - 2.0 * set as f64);
        for i in 0..rods {
            let angle = TAU * f64::from(i) / f64::from(rods);
            line(drawing, on(bottom - inwards, angle, BALL), on(top - inwards, angle + way * turn, tall - BALL))?;
        }
    }
    let middle = Vec3::Z * (tall + 6.0);
    let mut cross = Drawing::default();
    for way in [Vec3::X, Vec3::Y] {
        line_by_middle(&mut cross, middle, middle + way * (top + 2.0))?;
    }
    let beside = Vec3::new(-(bottom + top + 45.0), 0.0, 0.0);
    let mut seen = Vec::new();
    for drawing in sets.iter().chain([&cross]) {
        for number in 0..drawing.curves.len() as u32 {
            let piece = drawing.segment(number)?;
            seen.push(draw::line(piece.start_point() + beside, piece.end_point() + beside)?);
        }
    }
    let seen = wires(&mut stage.shapes, &seen, 1.0)?;
    stage.mark("Lines of the sketch", seen)?;

    stage.step("Rods", "A rod along every line, with a ball at each end that sits against the ring.");
    for (set, (drawing, look)) in sets.iter().zip([Look::Copper, Look::Steel]).enumerate() {
        let radius = [bottom, top].map(|r| r - INNER * set as f64);
        // The length of a line between two circles, turned by the angle `turn` against each other.
        let flat = radius[0] * radius[0] + radius[1] * radius[1] - 2.0 * radius[0] * radius[1] * turn.cos();
        let length = (flat + (tall - 2.0 * BALL).powi(2)).sqrt();
        let name = ["Outer", "Inner"][set];
        stage.proof(format!("Length of an {} line", name.to_lowercase()), drawing.segment(0)?.length(), "mm", length);
        let mut pieces = Vec::new();
        for number in 0..drawing.curves.len() as u32 {
            let piece = drawing.segment(number)?;
            let (from, to) = (piece.start_point(), piece.end_point());
            let bar = rod(&mut stage.shapes, from, to, ROD)?;
            let ends = [sphere(&mut stage.shapes, from, BALL)?, sphere(&mut stage.shapes, to, BALL)?];
            pieces.push(join(&stage.shapes, &[&bar, &ends[0], &ends[1]])?);
        }
        // The rods do not touch each other, so they stay separate solids under one name.
        stage.show(format!("{name} rods"), look, together(&pieces)?)?;
    }

    stage.step("Foot and upper ring", "A wooden disc below, a wooden ring above.");
    let foot = raise(&mut stage.shapes, &level(-10.0), &[circle(Vec3::ZERO, bottom + 9.0)], 10.0)?;
    stage.show("Foot", Look::Wood, foot)?;
    let borders = [circle(Vec3::ZERO, top + 5.0), round_hole(Vec3::ZERO, top - INNER - 5.0)];
    let ring = raise(&mut stage.shapes, &level(tall), &borders, 6.0)?;
    stage.show("Upper ring", Look::Wood, ring)?;

    stage.step(
        "Cross",
        "Two lines, each drawn from the middle of the ring to one end, carry a knob. Each runs as far the other way.",
    );
    let mut bars: Vec<Body> = Vec::new();
    for (number, way) in [Vec3::X, Vec3::Y].into_iter().enumerate() {
        let piece = cross.segment(number as u32)?;
        stage.proof(format!("Length of cross line {}", number + 1), piece.length(), "mm", 2.0 * (top + 2.0));
        let side = Vec3::new(way.y, way.x, 0.0) * 2.5;
        let (from, to) = (piece.start_point() - side, piece.end_point() + side + Vec3::Z * 3.0);
        bars.push(block(&mut stage.shapes, from, to)?);
    }
    let knob = sphere(&mut stage.shapes, middle + Vec3::Z * 8.0, 8.0)?;
    let cross = join(&stage.shapes, &[&bars[0], &bars[1], &knob])?;
    stage.show("Cross and knob", Look::Black, cross)?;

    stage.step("Bulb", "A brass socket on the foot holds the bulb.");
    let socket =
        cone(&mut stage.shapes, End { centre: Vec3::ZERO, radius: 11.0 }, End { centre: Vec3::Z * 24.0, radius: 9.0 })?;
    stage.show("Socket", Look::Brass, socket)?;
    let glass = sphere(&mut stage.shapes, Vec3::Z * 47.0, 15.0)?;
    let neck = rod(&mut stage.shapes, Vec3::Z * 24.0, Vec3::Z * 40.0, 7.0)?;
    let bulb = join(&stage.shapes, &[&glass, &neck])?;
    stage.show("Bulb", Look::White, bulb)
}
