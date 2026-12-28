// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A loose wire in space goes to the nearest places of a stone, on its round faces and along its sharp rim.

use super::{curves, smooth};
use crate::draw::{arrow, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Result, Shapes, Vec3,
    curve::Segment,
    cut, intersect,
    solid::{sphere, torus},
    topology,
    view::{Throw, project_on},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "pendant",
    name: "Pendant wound with wire",
    about: "A clear stone, shaped like a lens, held by a golden wire. The wire is first drawn as a loose spiral that floats \
            around the stone. Then each of its points goes to the nearest place of the stone, and so the wire follows both \
            round faces and goes over the sharp rim.",
    look_at: "The orange spiral is the loose drawing, and the arrows show the shortest ways to the stone. On the round \
              faces they meet the stone squarely. Beside the rim many points share the edge, and there the wire \
              follows it.",
    variants: &["to the nearest point"],
    settings: &[
        Setting::count("turns", "Turns of the wire", 3, 1, 4),
        Setting::length("loose", "How loose the spiral is", 9.0, 5.0, 12.0),
        Setting::length("wire", "Thickness of the wire", 1.6, 1.0, 2.0),
        Setting::length("thick", "Thickness of the stone", 20.0, 18.0, 28.0),
    ],
    build,
};

/// The radius of the sharp rim.
const RIM: f64 = 28.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turns, loose, wire) = (values.count("turns")?, values.number("loose")?, values.number("wire")?);
    let thick = values.number("thick")?;

    stage.step("Stone", format!("What two large balls have in common: {thick} mm thick, with a sharp rim around it."));
    // The radius of a ball that rises half the thickness over the circle of the rim.
    let rise = thick / 2.0;
    let radius = (RIM * RIM + rise * rise) / (2.0 * rise);
    let back = radius - rise;
    let stone = lens(&mut stage.shapes, radius, back)?;
    stage.before("Stone without a hole", stone.clone())?;

    stage.step("Loose wire", format!("A spiral with {turns} turns that floats about {loose} mm away from the stone."));
    let steps = turns * 16;
    let place = |step: u32| {
        let part = f64::from(step) / f64::from(steps);
        let (sin, cos) = (part * f64::from(turns) * TAU).sin_cos();
        let z = (0.5 - part) * 1.3 * RIM;
        let wide = (RIM * RIM - z * z).sqrt() + loose;
        Vec3::new(sin * wide, -cos * (rise + loose), z)
    };
    let points: Vec<Vec3> = (0..=steps).map(place).collect();
    let spiral = smooth(&points)?;
    let red = wires(&mut stage.shapes, [&spiral], 0.7)?;
    stage.mark("Loose wire", red)?;

    stage.step("Tight wire", "Every point of the spiral goes to the nearest place of the stone.");
    let faces = topology(&stage.shapes, &stone)?;
    let found = project_on(&stage.shapes, (&stone, &faces), None, std::slice::from_ref(&spiral), Throw::Nearest)?;
    stage.note("Length of the loose wire", spiral.length(), "mm");
    let tight = curves(&found.wires);
    stage.note("Length of the tight wire", tight.iter().map(Segment::length).sum(), "mm");
    // The middle of the real wire keeps a small distance, so that the wire goes softly over the sharp rim.
    let golden = around(&tight, back, wire * 0.9 + 0.3)?;
    let golden = wires(&mut stage.shapes, [&golden], wire)?;
    let mut ways = Vec::new();
    for point in points.iter().step_by(4) {
        let foot = foot(&tight, *point)?;
        ways.push(arrow(&mut stage.shapes, *point, foot, 0.4)?);
    }
    // The first point lies before the front ball: its way there goes to the middle of the ball.
    let first = points[0];
    let gap = (first - Vec3::Y * back).length() - radius;
    stage.proof("Shortest way of the first point", (foot(&tight, first)? - first).length(), "mm", gap);
    stage.mark("Shortest ways", together(&ways)?)?;

    stage.step("Pendant", "The golden wire holds the stone, and a ring through a small hole takes the chain.");
    let across = Vec3::Y * thick;
    let place = Vec3::Z * (RIM - 3.6);
    let hole = rod(&mut stage.shapes, place - across, place + across, 2.2)?;
    let drilled = cut(&stage.shapes, &stone, &[&hole])?;
    stage.show("Stone", Look::Clear, drilled)?;
    stage.show("Wire", Look::Brass, golden)?;
    let ring = |stage: &mut Stage, z: f64, along: Vec3, size: f64| {
        torus(&mut stage.shapes, &Axis { origin: Vec3::Z * z, direction: along }, size, 0.9)
    };
    let rings = [ring(stage, RIM + 0.4, Vec3::X, 4.2)?, ring(stage, RIM + 6.3, Vec3::Y, 3.6)?];
    stage.show("Rings", Look::Brass, together(&rings)?)
}

/// The way of the real wire: beside the tight curve by a distance, square to the round faces, and around the rim.
fn around(tight: &[Segment], back: f64, distance: f64) -> Result<Segment> {
    // Away from the middle of the ball on whose face a piece lies.
    let out = |piece: &Segment, p: Vec3| {
        let side = piece.curve.point((piece.start + piece.end) / 2.0).y.signum();
        (p + Vec3::Y * (side * back)).unit().unwrap_or(Vec3::Z)
    };
    let mut points = Vec::new();
    for (number, piece) in tight.iter().enumerate() {
        let is_rim = piece.curve.point((piece.start + piece.end) / 2.0).y.abs() < 1e-4;
        let steps = if is_rim { 2 } else { (piece.length() / 1.5).ceil() as u32 };
        for step in u32::from(is_rim)..steps + u32::from(!is_rim) {
            let part = f64::from(step) / f64::from(steps);
            let p = piece.curve.point(piece.start + (piece.end - piece.start) * part);
            let way = match (is_rim, number.checked_sub(1).and_then(|before| tight.get(before)), tight.get(number + 1))
            {
                // On the rim the direction turns from the one face to the other.
                (true, Some(before), Some(after)) => out(before, p) * (1.0 - part) + out(after, p) * part,
                _ => out(piece, p),
            };
            points.push(p + way.unit().unwrap_or(Vec3::Z) * distance);
        }
    }
    smooth(&points)
}

/// What two balls before and behind the middle have in common.
fn lens(shapes: &mut Shapes, radius: f64, back: f64) -> Result<Body> {
    let one = sphere(shapes, Vec3::Y * back, radius)?;
    let other = sphere(shapes, Vec3::Y * -back, radius)?;
    intersect(shapes, &one, &other)
}

/// The place of the tight wire that is nearest to a point.
fn foot(tight: &[Segment], point: Vec3) -> Result<Vec3> {
    let near = tight.iter().map(|piece| {
        let (low, high) = (piece.start.min(piece.end), piece.start.max(piece.end));
        piece.curve.point(piece.curve.nearest(point).clamp(low, high))
    });
    let best = near.min_by(|a, b| (*a - point).length().total_cmp(&(*b - point).length()));
    best.ok_or_else(|| Error::broken("a stone without a wire"))
}
