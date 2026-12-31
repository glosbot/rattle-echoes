// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A flower pot with a band of a Greek key and a row of rosettes, laid flat and wrapped around its wall.

use crate::draw::{at, circle, level, polygon, raise, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Face, Result, Shapes, Vec3, cut,
    deform::wrap,
    measure, moved,
    relief::Seat,
    solid::{End, cone},
    surface::Surface,
    topology, turn,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "pot",
    name: "Flower pot with a frieze",
    about: "A band of ornament is drawn flat, then laid around the wall of a pot. On a cone or a cylinder, laying around is \
            the reverse of unrolling, so nothing in the ornament is stretched.",
    look_at: "The flat ornament lies beside the pot. Change the lean of the wall, the number of pieces and how far they \
              stand out.",
    variants: &["lay a flat relief around a face"],
    settings: &[
        Setting::angle("lean", "Lean of the wall", 8.0, 0.0, 14.0),
        Setting::count("pieces", "Pieces around the pot", 10, 8, 12),
        Setting::length("relief", "Height of the relief", 2.0, 1.0, 3.0),
    ],
    build,
};

/// Height of the pot, the radius at its foot and the thickness of its wall.
const HIGH: f64 = 100.0;
const FOOT: f64 = 46.0;
const WALL: f64 = 3.5;
const WITHIN: f64 = 2e-3;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lean, pieces, relief) = (values.angle("lean")?, values.count("pieces")?, values.number("relief")?);
    let top = FOOT + HIGH * lean.tan();

    stage.step("Pot", format!("A cone from {FOOT} to {top:.1} mm radius, hollowed with a wall of {WALL} mm."));
    let outer =
        cone(&mut stage.shapes, End { centre: Vec3::ZERO, radius: FOOT }, End { centre: Vec3::Z * HIGH, radius: top })?;
    let inner = cone(
        &mut stage.shapes,
        End { centre: Vec3::Z * WALL, radius: FOOT - WALL + WALL * lean.tan() },
        End { centre: Vec3::Z * (HIGH + 1.0), radius: top - WALL + lean.tan() },
    )?;
    let hollow = cut(&stage.shapes, &outer, &[&inner])?;
    let rim = ring(&mut stage.shapes, top - 1.0, top + 4.0, HIGH - 7.0, 7.0)?;
    let rim = cut(&stage.shapes, &rim, &[&outer])?;

    stage.step("Flat ornament", "One key of the band and one rosette, drawn flat on a plane.");
    let key = greek_key(&mut stage.shapes, relief)?;
    let rosette = rosette(&mut stage.shapes, relief)?;
    let face = wall(&stage.shapes, &outer)?;

    stage.step(
        "Lay around",
        format!("Each is laid onto the wall at its seat; the pot is round, so it repeats {pieces} times."),
    );
    let mut placed = Vec::new();
    for (name, flat, height) in [("key", &key, 40.0), ("rosette", &rosette, 72.0)] {
        let radius = FOOT + height * lean.tan();
        let seat = Seat { point: Vec3::new(radius, 0.0, height), direction: Vec3::Y };
        let laid = wrap(&mut stage.shapes, flat, &outer, face, &seat, WITHIN)?.body;
        // A cone or a cylinder only unrolls, so the outline keeps its area; the height adds what the wall curves.
        let new = measure(&stage.shapes, &laid)?.volume;
        let old = measure(&stage.shapes, flat)?.volume;
        stage.note(format!("Volume of the laid {name} beside the flat one"), new / old, "");
        placed.push((name, flat, laid));
    }
    stage.show("Pot", Look::Copper, hollow)?;
    stage.show("Rim", Look::Copper, rim)?;
    let up = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    for (name, flat, laid) in placed {
        let mut all = Vec::new();
        for k in 0..pieces {
            let spin = turn(&up, TAU * f64::from(k) / f64::from(pieces))?;
            all.push(moved(&mut stage.shapes, &laid, &spin)?);
        }
        stage.show(format!("Ornament: {name}s"), Look::White, together(&all)?)?;
        let height = if name == "key" { 40.0 } else { 72.0 };
        let aside =
            echoes_kernel::Matrix { origin: Vec3::new(top + 40.0, 0.0, height), ..echoes_kernel::Matrix::IDENTITY };
        // Upright, to be seen beside the pot.
        let upright = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, TAU / 4.0)?;
        let copy = moved(&mut stage.shapes, flat, &upright.then(&aside))?;
        stage.show(format!("Flat {name}"), Look::White, copy)?;
    }
    Ok(())
}

/// A flat ring about the axis.
fn ring(shapes: &mut Shapes, inside: f64, outside: f64, low: f64, high: f64) -> Result<Body> {
    raise(shapes, &level(low), &[circle(Vec3::ZERO, outside), round_hole(Vec3::ZERO, inside)], high)
}

/// The number of the face of the cone that runs around the axis.
fn wall(shapes: &Shapes, pot: &Body) -> Result<u32> {
    let parts = topology(shapes, pot)?;
    let round = |face: &Face| !matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. });
    let found = parts.faces.iter().position(round);
    found.map(|k| k as u32).ok_or_else(|| echoes_kernel::Error::argument("the pot has no wall"))
}

/// A hook of a Greek key, 22 wide and 20 high, about the origin: one closed line of strokes.
fn greek_key(shapes: &mut Shapes, relief: f64) -> Result<Body> {
    // Base, up the left side, along the top, down the right, and inwards: a square spiral of strokes.
    let c = [
        at(0.0, 0.0),
        at(22.0, 0.0),
        at(22.0, 2.4),
        at(2.4, 2.4),
        at(2.4, 17.6),
        at(17.6, 17.6),
        at(17.6, 7.2),
        at(9.6, 7.2),
        at(9.6, 12.4),
        at(12.4, 12.4),
        at(12.4, 9.6),
        at(15.2, 9.6),
        at(15.2, 14.8),
        at(7.2, 14.8),
        at(7.2, 4.8),
        at(20.0, 4.8),
        at(20.0, 20.0),
        at(0.0, 20.0),
    ];
    let centred: Vec<Vec3> = c.iter().map(|p| *p - at(11.0, 10.0)).collect();
    raise(shapes, &level(0.0), &[polygon(&centred)?], relief)
}

/// A flower of eight round petals around a hole, as one outline of straight pieces.
fn rosette(shapes: &mut Shapes, relief: f64) -> Result<Body> {
    let corners: Vec<Vec3> = (0..64)
        .map(|k| {
            let a = TAU * f64::from(k) / 64.0;
            let r = 6.0 + 2.2 * (4.0 * a).cos().abs();
            at(r * a.cos(), r * a.sin())
        })
        .collect();
    raise(shapes, &level(0.0), &[polygon(&corners)?, round_hole(at(0.0, 0.0), 2.6)], relief)
}
