// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Straight lines in the drawing of a ring: they become the windings of a coil.

use super::card;
use crate::draw::{at, circle, level, line, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Frame, Result, Vec3,
    curve::Segment,
    cut,
    solid::{PathCorners, Pipe, PipeSection, pipe, torus},
    surface::Surface,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "ring_coil",
    name: "Coil on a ring core",
    about: "A choke with two windings, as it sits in many power supplies. Drawn flat, with the angle around the ring to \
            the right and the angle around its round section upwards, each winding is one straight line. Laid onto the \
            ring, the line becomes evenly spaced turns of copper wire.",
    look_at: "The two straight lines on the card are the two windings. More turns make them steeper, a larger share of \
              the ring makes them flatter.",
    variants: &["drawn in the parameters of the surface"],
    settings: &[
        Setting::count("turns", "Turns of each winding", 8, 3, 11),
        Setting::angle("share", "Part of the ring under one winding", 140.0, 110.0, 155.0),
        Setting::length("wire", "Thickness of the wire", 1.5, 0.5, 1.5),
        Setting::length("core", "Thickness of the core", 9.0, 6.0, 10.0),
    ],
    build,
};

/// The middle circle of the core.
const RING: f64 = 16.0;
/// Between the core and the wire: the varnish of the core.
const GAP: f64 = 0.1;
/// The thickness of the board, and how far it lies below the middle of the core.
const BOARD: f64 = 1.6;
const DEEP: f64 = 9.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turns, share) = (f64::from(values.count("turns")?), values.angle("share")?);
    let (wire, core) = (values.number("wire")?, values.number("core")? / 2.0);

    stage.step(
        "Core",
        format!("A ring of iron powder, {} mm wide in the middle and {} mm thick.", 2.0 * RING, 2.0 * core),
    );
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let ring = torus(&mut stage.shapes, &axis, RING, core)?;
    stage.show("Core", Look::Black, ring)?;

    stage.step("Drawing", "Two straight lines: once along a part of the ring, and many times around its section.");
    // Half a turn more, so that a winding begins outside and ends inside: there both ends come from below.
    let around = TAU * (turns + 0.5);
    // `right` and `up` are the lengths of a unit in the drawing: 1 as the ring takes it, more as the card shows it.
    let drawing = |right: f64, up: f64| {
        let one = |middle: f64| {
            line(at((middle - share / 2.0) * right, 0.0), at((middle + share / 2.0) * right, around * up))
        };
        [-PI / 2.0, PI / 2.0].map(one).into_iter().collect::<Result<Vec<_>>>()
    };
    let lines = drawing(1.0, 1.0)?;
    let on_card = drawing(11.0, 0.6)?;
    let place = Frame { origin: Vec3::new(0.0, 34.0, -DEEP + 4.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let corners = [at(-36.0, -4.0), at(36.0, 48.0)];
    let (paper, drawn) = card(&mut stage.shapes, &place, corners, &on_card, 1.0)?;
    stage.show("Card with the flat drawing", Look::Blue, paper)?;
    stage.mark("Windings, drawn flat", drawn)?;

    stage.step(
        "Windings",
        format!("The lines laid onto a ring that is thicker by the wire: {turns} and a half turns each."),
    );
    let minor = core + GAP + wire / 2.0;
    let skin = Surface::Torus { frame: Frame::WORLD, major: RING, minor };
    let mut holes = Vec::new();
    for (number, flat) in lines.iter().enumerate() {
        let coil = skin.drawn(flat, 1e-5)?;
        let name = if number == 0 { "Front winding" } else { "Back winding" };
        stage.proof(format!("{name}, length on the core"), coil.length(), "mm", length(minor, share, around));
        // The ends go on straight, down through the board.
        let (first, last) = (coil.reversed(), coil.clone());
        let (from, to) = (below(&first), below(&last));
        holes.extend([from, to].map(|end| at(end.x, end.y)));
        let path = [line(from, first.end_point())?, coil, line(last.end_point(), to)?];
        let along = Pipe {
            path: &path,
            section: PipeSection::Round,
            size: wire,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        };
        let copper = pipe(&mut stage.shapes, &along)?;
        stage.show(name, Look::Copper, copper)?;
    }

    stage.step("Board", "The four ends go through a circuit board.");
    let edge = at(29.0, 27.0);
    let plate = raise(&mut stage.shapes, &level(-DEEP - BOARD), &[rounded_rectangle(-edge, edge, 3.0)?], BOARD)?;
    let round: Result<Vec<_>> = holes
        .iter()
        .map(|hole| {
            raise(&mut stage.shapes, &level(-DEEP - BOARD - 1.0), &[circle(*hole, wire / 2.0 + 0.4)], BOARD + 2.0)
        })
        .collect();
    let round = round?;
    let plate = cut(&stage.shapes, &plate, &round.iter().collect::<Vec<_>>())?;
    stage.show("Board", Look::Green, plate)
}

/// Where a wire comes out 2 mm below the board, when it goes on straight from the end of this curve.
fn below(curve: &Segment) -> Vec3 {
    let way = curve.curve.tangent(curve.end).unwrap_or(-Vec3::Z);
    let from = curve.end_point();
    from + way * ((-DEEP - BOARD - 2.0 - from.z) / way.z)
}

/// The length of a winding by the formula of the ring: around the axis with the radius of the place, and around the
/// section, both at once.
fn length(minor: f64, share: f64, around: f64) -> f64 {
    const STEPS: u32 = 50_000;
    let speed = |step: u32| {
        let angle = around * (f64::from(step) + 0.5) / f64::from(STEPS);
        ((RING + minor * angle.cos()) * share).hypot(minor * around)
    };
    (0..STEPS).map(speed).sum::<f64>() / f64::from(STEPS)
}
