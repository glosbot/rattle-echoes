// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A whole chair frame is one square tube: the path runs up one side, along the floor, across and back up the other.

use super::{VARIANT, bent, length, plain, section_area};
use crate::draw::{at, raise, rectangle, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Shapes, Vec3, measure,
    solid::{PathCorners, Pipe, PipeSection, pipe},
};

pub(super) const EXAMPLE: Example = Example {
    key: "chair",
    name: "Cantilever chair of one square tube",
    about: "A chair whose whole frame is one square tube along one path, with a wooden seat and back. The tube ends \
            stay open above the back and get plugs, which float above them.",
    look_at: "Follow the tube from one open end to the other and look into the ends. Change the corners from bends to \
              sharp mitres, or to mitres whose outside is turned round.",
    variants: &[VARIANT],
    settings: &[
        Setting::choice("corners", "Corners of the tube", &["bent", "mitred", "mitred, round outside"]),
        Setting::length("radius", "Radius of the bends", 55.0, 30.0, 80.0),
        Setting::length("side", "Side of the square tube", 30.0, 24.0, 40.0),
        Setting::length("wall", "Wall of the tube", 3.0, 1.5, 5.0),
    ],
    build,
};

/// Half the width between the two sides, the height of the seat rails and of the ends above the back.
const HALF: f64 = 220.0;
const SEAT: f64 = 450.0;
const TOP: f64 = 860.0;
/// Where the back leaves the seat and where it ends, in depth.
const HIP: f64 = 190.0;
const LEAN: f64 = 280.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (side, wall) = (values.number("side")?, values.number("wall")?);
    let corners = values.choice("corners")?;
    let radius = if corners == "bent" { values.number("radius")? } else { 0.0 };
    let low = side / 2.0;
    let v = Vec3::new;
    let points = [
        v(-HALF, LEAN, TOP),
        v(-HALF, HIP, SEAT),
        v(-HALF, -220.0, SEAT),
        v(-HALF, -220.0, low),
        v(-HALF, 220.0, low),
        v(HALF, 220.0, low),
        v(HALF, -220.0, low),
        v(HALF, -220.0, SEAT),
        v(HALF, HIP, SEAT),
        v(HALF, LEAN, TOP),
    ];
    let path = bent(&points, radius)?;
    let round = corners == "mitred, round outside";

    stage.step("Path", format!("Ten points joined by straight pieces; the corners are {corners}."));
    let wires = crate::draw::wires(&mut stage.shapes, &path, 3.0)?;
    stage.tool("Path of the frame", wires)?;
    stage.step("Frame", format!("A square tube of {side} mm with a wall of {wall} mm along the whole path."));
    let ways = if round { PathCorners::Rounded } else { PathCorners::Cut };
    let frame = Pipe { wall: Some(wall), corners: ways, ..plain(&path, PipeSection::Square, side) };
    let frame = pipe(&mut stage.shapes, &frame)?;
    let volume = measure(&stage.shapes, &frame)?.volume;
    // Where the outside turns round, the corner lacks what reaches beyond the turn
    let mut lacking = 0.0;
    if round {
        let moment = (side.powi(3) - (side - 2.0 * wall).powi(3)) / 8.0;
        for corner in points.windows(3) {
            let (a, b) = ((corner[1] - corner[0]).unit(), (corner[2] - corner[1]).unit());
            let (a, b) = a.zip(b).ok_or_else(|| Error::argument("two points at one place"))?;
            let turn = a.dot(b).clamp(-1.0, 1.0).acos();
            lacking += (2.0 * (turn / 2.0).tan() - turn) * moment;
        }
    }
    let expected = section_area(PipeSection::Square, side, Some(wall)) * length(&path) - lacking;
    stage.proof("Volume of the tube", volume, "mm³", expected);
    stage.show("Frame", Look::Black, frame)?;

    seat(stage, side)?;
    back(stage, side)?;
    plugs(stage, side, wall)
}

/// A board lying in a plane: from one side to the other, between two distances along the y axis of the plane.
fn board(shapes: &mut Shapes, place: &Frame, from: f64, to: f64) -> Result<echoes_kernel::Body> {
    let outline = rectangle(at(-HALF - 30.0, from), at(HALF + 30.0, to))?;
    raise(shapes, place, &[outline], 18.0)
}

fn seat(stage: &mut Stage, side: f64) -> Result<()> {
    stage.step("Seat", "Four boards of 18 mm across the two seat rails.");
    let place = Frame { origin: Vec3::Z * (SEAT + side / 2.0), ..Frame::WORLD };
    let mut boards = Vec::new();
    for i in 0..4 {
        let from = -225.0 + 98.0 * f64::from(i);
        boards.push(board(&mut stage.shapes, &place, from, from + 88.0)?);
    }
    let boards = together(&boards)?;
    stage.show("Seat", Look::Wood, boards)?;
    let mut screws = Vec::new();
    for i in 0..4 {
        for x in [-HALF, HALF] {
            let from = Vec3::new(x, -181.0 + 98.0 * f64::from(i), SEAT + side / 2.0 + 18.0);
            screws.push(rod(&mut stage.shapes, from, from + Vec3::Z * 3.0, 7.0)?);
        }
    }
    let screws = together(&screws)?;
    stage.show("Screws", Look::Brass, screws)
}

fn back(stage: &mut Stage, side: f64) -> Result<()> {
    stage.step("Back", "Two boards on the front of the leaning uprights.");
    let foot = Vec3::new(0.0, HIP, SEAT);
    let up = (Vec3::new(0.0, LEAN, TOP) - foot).unit().ok_or_else(|| Error::broken("the back"))?;
    let front = Vec3::new(0.0, -up.z, up.y);
    let place = Frame::new(foot + front * (side / 2.0), front, Vec3::X)
        .ok_or_else(|| Error::broken("the plane of the back"))?;
    let boards = [board(&mut stage.shapes, &place, 170.0, 250.0)?, board(&mut stage.shapes, &place, 280.0, 390.0)?];
    let boards = together(&boards)?;
    stage.show("Back", Look::Wood, boards)
}

/// A plug for each open end, drawn above it.
fn plugs(stage: &mut Stage, side: f64, wall: f64) -> Result<()> {
    stage.step("Plugs", "A square plug for each end: a pin that fits into the tube under a lid as wide as the tube.");
    let inside = side - 2.0 * wall - 0.4;
    let mut all = Vec::new();
    for x in [-HALF, HALF] {
        let end = Vec3::new(x, LEAN, TOP);
        let up = (end - Vec3::new(x, HIP, SEAT)).unit().ok_or_else(|| Error::broken("an upright"))?;
        let pin = [crate::draw::line(end + up * 40.0, end + up * 70.0)?];
        all.push(pipe(&mut stage.shapes, &plain(&pin, PipeSection::Square, inside))?);
        let lid = [crate::draw::line(end + up * 70.0, end + up * 76.0)?];
        all.push(pipe(&mut stage.shapes, &plain(&lid, PipeSection::Square, side))?);
    }
    for (name, body) in ["Left pin", "Left lid", "Right pin", "Right lid"].into_iter().zip(all) {
        stage.show(name, Look::Red, body)?;
    }
    Ok(())
}
