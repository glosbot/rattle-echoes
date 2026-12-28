// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A groove is the room of the cutter, taken out of the plate.

use crate::draw::{arc, at, level, line, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, join, measure, moved,
    solid::{End, SweepSolid, cone, sphere, sweep_solid},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "milling",
    name: "Marble run on the milling machine",
    about: "A board of wood gets its grooves from two cutters. A ball cutter runs along lines and bends and leaves the round \
            groove in which a marble rolls. A flat cutter goes in zigzag and leaves a groove with a flat floor. Each groove \
            is the room that the head of the cutter passes through, taken away from the board.",
    look_at: "Switch on the rooms of the two cutters. Make the bends of the marble run wider, or let the cutters go \
              deeper. The cutters stand where they have finished.",
    variants: &["the room that a moving tool passes through"],
    settings: &[
        Setting::length("ball", "Radius of the ball cutter", 7.0, 4.0, 9.0),
        Setting::length("depth", "Depth of the round groove", 7.0, 3.0, 12.0),
        Setting::length("flat", "Radius of the flat cutter", 4.0, 2.0, 6.0),
        Setting::length("floor", "Depth of the flat groove", 6.0, 2.0, 14.0),
    ],
    build,
};

/// The thickness of the board; its top lies at 0.
const THICK: f64 = 20.0;
/// The radius of the bends of the run.
const BEND: f64 = 15.0;
/// The turns of the zigzag, and where it runs.
const TEETH: usize = 8;
const FRONT: f64 = -58.0;
const BACK: f64 = -42.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Board", "Wood, 220 x 150 x 20 mm, with round corners.");
    let outline = rounded_rectangle(at(-110.0, -75.0), at(110.0, 75.0), 12.0)?;
    let board = raise(&mut stage.shapes, &level(-THICK), &[outline], THICK)?;
    stage.before("Raw board", board.clone())?;

    let (radius, depth) = (values.number("ball")?, values.number("depth")?);
    stage.step("Ball cutter", format!("A ball with the radius {radius} mm runs through three lanes, {depth} mm deep."));
    let height = radius - depth;
    let run = run(height)?;
    let head = sphere(&mut stage.shapes, run[0].start_point(), radius)?;
    let round = sweep_solid(&mut stage.shapes, &SweepSolid { body: &head, path: &run, keeps_direction: true })?;
    let length: f64 = run.iter().map(Segment::length).sum();
    // A pipe around the way of its centre, and one ball for both ends together.
    let expected = PI * radius * radius * length + 4.0 / 3.0 * PI * radius.powi(3);
    stage.proof("Room of the ball", measure(&stage.shapes, &round)?.volume, "mm³", expected);
    stage.tool("Room of the ball cutter", round.clone())?;
    // The shank is as wide as the ball, so a groove deeper than the ball gets upright walls: a second, flat room.
    let mut away = vec![round];
    if height < 0.0 {
        away.extend(walls(&mut stage.shapes, &run, radius, height)?);
    }

    let (radius, floor) = (values.number("flat")?, values.number("floor")?);
    stage.step(
        "Flat cutter",
        format!("A round bar with the radius {radius} mm in zigzag. At each corner it leaves a round one."),
    );
    let step = 190.0 / TEETH as f64;
    let corner = |i: usize| at(95.0 - step * i as f64, if i.is_multiple_of(2) { FRONT } else { BACK });
    let zigzag = (0..TEETH).map(|i| line(corner(i), corner(i + 1))).collect::<Result<Vec<_>>>()?;
    let tip = rod(&mut stage.shapes, corner(0) - Vec3::Z * floor, corner(0) + Vec3::Z * 2.0, radius)?;
    let flat = sweep_solid(&mut stage.shapes, &SweepSolid { body: &tip, path: &zigzag, keeps_direction: true })?;
    let turn = 2.0 * ((BACK - FRONT) / step).atan();
    // Strips, half a disc at each end, and at each corner a piece of a disc outside and an overlap inside.
    let strips = 2.0 * radius * step.hypot(BACK - FRONT) * TEETH as f64 + PI * radius * radius;
    let area = strips - (TEETH - 1) as f64 * radius * radius * ((turn / 2.0).tan() - turn / 2.0);
    stage.proof("Room of the flat cutter", measure(&stage.shapes, &flat)?.volume, "mm³", area * (floor + 2.0));
    stage.tool("Room of the flat cutter", flat.clone())?;
    away.push(flat);

    stage.step("Grooves", "The board without the rooms of both cutters.");
    let board = cut(&stage.shapes, &board, &away.iter().collect::<Vec<_>>())?;
    stage.show("Board", Look::Wood, board)?;

    stage.step("Machine", "Both cutters stand at the ends of their ways, each in its holder.");
    let end = run[run.len() - 1].end_point();
    let ball = values.number("ball")?;
    let head = sphere(&mut stage.shapes, end, ball)?;
    let shank = rod(&mut stage.shapes, end, end + Vec3::Z * 45.0, ball)?;
    let cutter = join(&stage.shapes, &[&head, &shank])?;
    stage.show("Ball cutter", Look::Brass, cutter)?;
    holder(stage, "Holder of the ball cutter", end + Vec3::Z * 40.0)?;
    let end = corner(TEETH) - Vec3::Z * floor;
    let cutter = rod(&mut stage.shapes, end, end + Vec3::Z * 45.0, radius)?;
    stage.show("Flat cutter", Look::Brass, cutter)?;
    holder(stage, "Holder of the flat cutter", end + Vec3::Z * 40.0)?;
    let marble = sphere(&mut stage.shapes, at(-20.0, 52.5) + Vec3::Z * (4.0 - depth), 4.0)?;
    stage.show("Marble", Look::Red, marble)
}

/// Three lanes from the back to the front, joined by two bends. The cutter runs at this height.
fn run(height: f64) -> Result<Vec<Segment>> {
    let lift = Vec3::Z * height;
    let lane = |number: usize| 52.5 - 2.0 * BEND * number as f64;
    let mut way = Vec::new();
    for number in 0..3 {
        let y = lane(number);
        let (from, to) = if number == 0 { (-85.0, 80.0) } else { (-80.0, 80.0) };
        let right = number % 2 == 0;
        let (first, last) = if right { (from, to) } else { (to, -to) };
        way.push(line(at(first, y) + lift, at(last, y) + lift)?);
        if number < 2 {
            let end = if right { -FRAC_PI_2 } else { 3.0 * FRAC_PI_2 };
            way.push(arc(at(last, y - BEND) + lift, BEND, FRAC_PI_2, end));
        }
    }
    Ok(way)
}

/// The upright walls above the middle of the ball: round bars on the straight lanes, and bent slots in the bends.
fn walls(shapes: &mut Shapes, run: &[Segment], radius: f64, height: f64) -> Result<Vec<Body>> {
    let mut all = Vec::new();
    for piece in run {
        let start = piece.start_point();
        if let Curve::Circle { frame, .. } = &piece.curve {
            let place = Frame { origin: Vec3::new(0.0, 0.0, height), ..Frame::WORLD };
            let middle = at(frame.origin.x, frame.origin.y);
            let (from, to) = (piece.start.min(piece.end), piece.start.max(piece.end));
            let (outer, inner) = (arc(middle, BEND + radius, from, to), arc(middle, BEND - radius, to, from));
            let ends = [line(outer.end_point(), inner.start_point())?, line(inner.end_point(), outer.start_point())?];
            let [first, last] = ends;
            all.push(raise(shapes, &place, &[crate::draw::border([outer, first, inner, last])], 2.0 - height)?);
        } else {
            let bar = rod(shapes, start, Vec3::new(start.x, start.y, 2.0), radius)?;
            let way = SweepSolid { body: &bar, path: std::slice::from_ref(piece), keeps_direction: true };
            all.push(sweep_solid(shapes, &way)?);
        }
    }
    Ok(all)
}

/// The end of a spindle that holds a cutter.
fn holder(stage: &mut Stage, name: &str, foot: Vec3) -> Result<()> {
    let ring = |height: f64, radius: f64| End { centre: Vec3::Z * height, radius };
    let nut = cone(&mut stage.shapes, ring(0.0, 11.0), ring(12.0, 15.0))?;
    let body = rod(&mut stage.shapes, Vec3::Z * 12.0, Vec3::Z * 45.0, 15.0)?;
    let collar = rod(&mut stage.shapes, Vec3::Z * 25.0, Vec3::Z * 32.0, 19.0)?;
    let whole = join(&stage.shapes, &[&nut, &body, &collar])?;
    let whole = moved(&mut stage.shapes, &whole, &Matrix { origin: foot, ..Matrix::IDENTITY })?;
    stage.show(name, Look::Steel, whole)
}
