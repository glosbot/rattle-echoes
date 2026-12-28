// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The mould of a chess pawn that lies on its side.

use super::{shifted, turned_over, upwards};
use crate::draw::{arc, at, border, line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, cut, measure,
    mould::split_mould,
    solid::{End, Revolve, cone, cuboid, revolve},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "chess_pawn",
    name: "Two-part mould for a chess pawn",
    about: "A pawn is cast lying on its side. The step finds the line around it where the two halves of the mould must \
            meet, divides its round faces there, and cuts a block into the two halves.",
    look_at: "The orange line on the pawn is where the halves meet. Both halves lie open with their cavities up; the \
              pawn floats over the lower one. The pins set the halves to each other.",
    variants: &["parting lines of a part", "block divided into its two halves around a part"],
    settings: &[
        Setting::length("head", "Radius of the head", 11.0, 9.0, 13.0),
        Setting::length("rim", "Steel around the pawn", 10.0, 8.0, 16.0),
        Setting::length("lift", "Height of the pawn above the mould", 34.0, 20.0, 45.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (head, rim) = (values.number("head")?, values.number("rim")?);
    let lift = values.number("lift")?;

    stage.step(
        "Pawn",
        "A foot, two rings, a tapering body and a round head, each a cone or a ball, joined into one piece.",
    );
    let shapes = &mut stage.shapes;
    let pawn = pawn(shapes, head)?;
    stage.before("Pawn before the mould", pawn.clone())?;

    stage.step("Parting line", "The line where faces that look up meet faces that look down.");
    let found = upwards(stage, &pawn)?;
    let edges = found.lines.iter().flat_map(|line| &line.edges);
    let curves: Vec<_> = edges.map(|(edge, _)| found.topology.edges[*edge as usize].curve.clone()).collect();
    let length: f64 = found
        .lines
        .iter()
        .flat_map(|line| &line.edges)
        .map(|(edge, _)| found.topology.edges[*edge as usize].length)
        .sum();
    stage.note("Parting lines", found.lines.len() as f64, "");
    stage.note("Length of the parting line", length, "mm");

    stage.step("Mould block", format!("A block with {rim} mm of steel around the pawn, divided along the line."));
    let (low, high) = (-40.0 - rim, 20.0 + head + rim);
    let size = Vec3::new(high - low, 2.0 * (18.0 + rim), 2.0 * (18.0 + rim));
    let middle = Frame { origin: Vec3::new((low + high) / 2.0, 0.0, 0.0), ..Frame::WORLD };
    let block = cuboid(&mut stage.shapes, &middle, size)?;
    let halves = split_mould(&mut stage.shapes, &found, &block, None)?;
    let volume = |shapes: &Shapes, body: &Body| Ok::<_, echoes_kernel::Error>(measure(shapes, body)?.volume);
    let filled =
        volume(&stage.shapes, &halves.front)? + volume(&stage.shapes, &halves.back)? + volume(&stage.shapes, &pawn)?;
    stage.proof("The two halves and the pawn", filled, "mm³", size.x * size.y * size.z);

    stage.step("Pins", "Two steel pins in the lower half, with holes for them in the upper one.");
    let wide = 18.0 + rim / 2.0;
    let places = [Vec3::new(low + rim / 2.0 + 1.0, -wide, 0.0), Vec3::new(high - rim / 2.0 - 1.0, wide, 0.0)];
    let mut holes = Vec::new();
    let mut pins = Vec::new();
    for place in places {
        holes.push(peg(&mut stage.shapes, place, [-7.0, 7.0], 3.0)?);
        pins.push(peg(&mut stage.shapes, place, [-7.0, 6.0], 3.0)?);
    }
    let holes: Vec<&Body> = holes.iter().collect();
    let back = cut(&stage.shapes, &halves.back, &holes)?;
    let front = cut(&stage.shapes, &halves.front, &holes)?;
    stage.step("Open the mould", "Like a book: the upper half is turned over and laid beside the lower one.");
    let front = turned_over(&mut stage.shapes, &front, Vec3::X * (size.x + 14.0))?;
    stage.show("Lower half", Look::Aluminium, back)?;
    stage.show("Upper half", Look::Steel, front)?;
    stage.show("Pins", Look::Brass, crate::draw::together(&pins)?)?;
    let up = Vec3::Z * lift;
    let floating = shifted(&mut stage.shapes, &found.body, up)?;
    stage.show("Pawn", Look::Wood, floating)?;
    let ring = wires(&mut stage.shapes, &curves, 1.4)?;
    let ring = shifted(&mut stage.shapes, &ring, up)?;
    stage.mark("Parting line", ring)?;
    Ok(())
}

/// An upright round pin.
fn peg(shapes: &mut Shapes, place: Vec3, z: [f64; 2], radius: f64) -> Result<Body> {
    let end = |z: f64| End { centre: place + Vec3::Z * z, radius };
    cone(shapes, end(z[0]), end(z[1]))
}

/// The pawn along x, from its foot at -40 to its head around 20: half its outline turned once around. Each slope ends
/// where the next begins, because a flat ring between two of them could not be given to both halves.
fn pawn(shapes: &mut Shapes, head: f64) -> Result<Body> {
    let centre = at(20.0, 0.0);
    // The head meets the collar a little behind its widest place.
    let round = arc(centre, head, 0.0, 140f64.to_radians());
    let corners = [
        round.end_point(),
        at(9.0, 10.0),
        at(7.0, 10.0),
        at(5.0, 5.5),
        at(-24.0, 12.0),
        at(-27.0, 14.0),
        at(-31.0, 14.0),
        at(-35.0, 18.0),
        at(-40.0, 18.0),
        at(-40.0, 0.0),
        at(20.0 + head, 0.0),
    ];
    let mut pieces = vec![round];
    for (from, to) in corners.iter().zip(&corners[1..]) {
        pieces.push(line(*from, *to)?);
    }
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::X };
    let borders = [border(pieces)];
    revolve(shapes, &Revolve { place: Frame::WORLD, borders: &borders, axis, start: 0.0, end: TAU, solid: true })
}
