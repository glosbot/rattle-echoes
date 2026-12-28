// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A spiral antenna: two arms of copper on a round board, each a flat spiral, the second turned by half a turn.

use super::bare;
use crate::draw::{circle, level, polygon, raise, rectangle, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3,
    curve::Helix,
    cut, measure, moved,
    solid::{Sweep, sweep},
    turn,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "antenna",
    name: "Spiral antenna",
    about: "A radio antenna as it is printed on a circuit board. Each of its two arms is a flat spiral: it winds outwards \
            in one plane and its turns keep the same distance. The second arm is the first one turned by half a turn, \
            so the two lie between each other.",
    look_at: "The orange line beside the board is one bare spiral. Change the distance between the turns or their \
              number: the board grows with the arms.",
    variants: &["flat spiral"],
    settings: &[
        Setting::factor("turns", "Turns of each arm", 2.5, 1.5, 3.0),
        Setting::length("gap", "From one turn to the next", 7.0, 6.0, 9.0),
        Setting::length("width", "Width of the copper", 2.0, 1.0, 2.5),
        Setting::choice("hand", "Winding", &["To the left", "To the right"]),
    ],
    build,
};

/// The radius at which the arms begin, the thickness of the copper and that of the board.
const START: f64 = 3.0;
const COPPER: f64 = 0.5;
const BOARD: f64 = 1.6;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turns, gap, width) = (values.number("turns")?, values.number("gap")?, values.number("width")?);
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };

    stage.step("Flat spiral", format!("{turns} turns from {START} mm radius outwards, {gap} mm from turn to turn."));
    let middle = level(COPPER / 2.0);
    let mut spiral = Helix::spiral(middle, START, [gap, gap], turns)?;
    if values.choice("hand")? == "To the right" {
        spiral = spiral.other_hand();
    }
    let outer = spiral.radius_at(spiral.end());
    let board_radius = outer + 5.0;
    let path = spiral.segment(1e-5)?;
    let aside = Frame { origin: Vec3::X * -(board_radius + outer + 6.0), ..middle };
    let bare = bare(&mut stage.shapes, &Helix { frame: aside, ..spiral }, 0.8)?;
    stage.mark("Bare spiral", bare)?;

    stage.step("Arm", format!("A strip of copper, {width} mm wide and {COPPER} mm thick, is swept along the spiral."));
    let [start, way, ..] = spiral.derivatives(0.0);
    let way = way * (1.0 / way.length());
    let across = Vec3::Z.cross(way);
    let place = Frame::new(start, way, across).ok_or_else(|| Error::broken("a spiral without a start"))?;
    let section = rectangle(Vec3::new(-width / 2.0, -COPPER / 2.0, 0.0), Vec3::new(width / 2.0, COPPER / 2.0, 0.0))?;
    let step = Sweep {
        place,
        borders: std::slice::from_ref(&section),
        path: std::slice::from_ref(&path),
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    let arm = sweep(&mut stage.shapes, &step)?;
    // The length of a flat spiral with an even gap has a formula.
    let per_radian = gap / TAU;
    let along = |radius: f64| {
        let u = radius / per_radian;
        per_radian / 2.0 * (u * (1.0 + u * u).sqrt() + u.asinh())
    };
    let length = along(outer) - along(START);
    stage.proof("Length of one spiral", spiral.length(0.0, spiral.end()), "mm", length);
    let volume = measure(&stage.shapes, &arm)?.volume;
    stage.proof("Volume of one arm", volume, "mm³", width * COPPER * length);
    let second = moved(&mut stage.shapes, &arm, &turn(&axis, PI)?)?;
    stage.show("First arm", Look::Copper, arm)?;
    stage.show("Second arm", Look::Brass, second)?;

    stage.step("Board", "A round board with a hole at each start of an arm.");
    let mut board = raise(&mut stage.shapes, &level(-BOARD), &[circle(Vec3::ZERO, board_radius)], BOARD)?;
    // The pin stands just behind the start of its arm, so that they touch.
    let pin = start - way * 1.0;
    let pins = [Vec3::new(pin.x, pin.y, 0.0), Vec3::new(-pin.x, -pin.y, 0.0)];
    for pin in pins {
        let drill = rod(&mut stage.shapes, pin - Vec3::Z * 5.0, pin + Vec3::Z * 5.0, 1.0)?;
        board = cut(&stage.shapes, &board, &[&drill])?;
    }
    stage.show("Board", Look::Green, board)?;

    stage.step("Feed", "Two pins go through the board into a socket below it.");
    for (name, pin) in ["First pin", "Second pin"].into_iter().zip(pins) {
        let low = pin - Vec3::Z * (BOARD + 2.0);
        let body = rod(&mut stage.shapes, low, pin + Vec3::Z * 1.2, 1.0)?;
        stage.show(name, Look::Steel, body)?;
    }
    let nut: Vec<Vec3> =
        (0..6).map(|i| f64::from(i) * PI / 3.0).map(|a| Vec3::new(a.cos(), a.sin(), 0.0) * 5.5).collect();
    let socket = raise(&mut stage.shapes, &level(-BOARD - 7.0), &[polygon(&nut)?], 5.0)?;
    stage.show("Socket", Look::Black, socket)?;
    stage.note("Radius of the outer turn", outer, "mm");
    Ok(())
}
