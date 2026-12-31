// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pair of hexagon dumbbells: the heads are rolled round, the hollow edge at the handle stays.

use super::{painted, steiner};
use crate::draw::{at, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Matrix, Result, Vec3, edge::round_all, join, measure, moved, topology};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "dumbbell",
    name: "Hexagon dumbbell",
    about: "A dumbbell with heads of six sides, so that it does not roll away. All edges of the heads are rounded so that \
            they neither cut the hand nor the floor. The edge where the handle enters a head is an inner one: a ball \
            inside the metal does not round it, and it stays as it was.",
    look_at: "Yellow is what the ball made on the dumbbell in front; the one behind it is the same in one colour, and the grey \
              one is the sharp dumbbell. Look where the handle meets a head: no rounding there.",
    variants: &["every outer edge and corner, as rolled over by a ball"],
    settings: &[
        Setting::length("radius", "Radius of all edges and corners", 3.0, 1.0, 4.0),
        Setting::length("head", "Width of a head across its flats", 44.0, 36.0, 50.0),
        Setting::length("handle", "Diameter of the handle", 22.0, 18.0, 26.0),
    ],
    build,
};

/// The length of a head and of the handle between the heads.
const HEAD: f64 = 24.0;
const GRIP: f64 = 70.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (r, across, handle) = (values.number("radius")?, values.number("head")?, values.number("handle")?);

    stage.step("Sharp dumbbell", "Two hexagon heads and a round handle, joined into one body.");
    let sharp = dumbbell(stage, across, handle)?;
    stage.before("Sharp dumbbell", sharp.clone())?;

    stage.step("Roll the ball", format!("One call: every outer edge and corner with {r} mm. The hollow edges stay."));
    let faces = topology(&stage.shapes, &sharp)?;
    let body = round_all(&mut stage.shapes, &sharp, &faces, r)?;

    // Each head is a prism rolled over, by Steiner; the handle keeps its volume
    let (flats, long) = (across - 2.0 * r, HEAD - 2.0 * r);
    let (area, about) = (3f64.sqrt() / 2.0 * flats * flats, 2.0 * 3f64.sqrt() * flats);
    let head = steiner(area * long, 2.0 * area + about * long, PI / 2.0 * about + PI * long, r);
    let wanted = 2.0 * head + PI * handle * handle / 4.0 * GRIP;
    stage.proof("Volume of the dumbbell", measure(&stage.shapes, &body)?.volume, "mm³", wanted);
    painted(stage, "Dumbbell", &sharp, &body, Look::Black, Look::Yellow)?;

    stage.step("The same in one colour", "As it comes out, behind the painted one.");
    let behind = Matrix { origin: Vec3::Y * (across + 22.0), ..Matrix::IDENTITY };
    let twin = moved(&mut stage.shapes, &body, &behind)?;
    stage.show("Dumbbell as it comes out", Look::Black, twin)?;
    let farther = Matrix { origin: Vec3::Y * (2.0 * across + 44.0), ..Matrix::IDENTITY };
    let before = moved(&mut stage.shapes, &sharp, &farther)?;
    stage.show("Sharp dumbbell beside them", Look::Grey, before)
}

/// The dumbbell along x, lying on one flat of each head.
fn dumbbell(stage: &mut Stage, across: f64, handle: f64) -> Result<Body> {
    let corner = across / 3f64.sqrt();
    let six: Vec<Vec3> = (0..6)
        .map(|k| {
            let turn = f64::from(k) * PI / 3.0;
            at(corner * turn.cos(), corner * turn.sin() + across / 2.0)
        })
        .collect();
    let outline = [polygon(&six)?];
    let mut head = |from: f64| {
        // Seen from the side: the outline has y of space to the right and z up.
        let side = Frame { origin: Vec3::X * from, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        raise(&mut stage.shapes, &side, &outline, HEAD)
    };
    let left = head(-GRIP / 2.0 - HEAD)?;
    let right = head(GRIP / 2.0)?;
    let middle = Vec3::Z * (across / 2.0);
    let reach = Vec3::X * (GRIP / 2.0 + HEAD / 2.0);
    let bar = rod(&mut stage.shapes, middle - reach, middle + reach, handle / 2.0)?;
    join(&stage.shapes, &[&left, &right, &bar])
}
