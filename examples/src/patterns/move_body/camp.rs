// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A camp made of surfaces: every sheet of cloth is made once, then mirrored, copied, turned, scaled and repeated.

use crate::draw::{at, block, line, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, measure, mirror, moved,
    pattern::{Row, circle, copies, rows},
    scale,
    solid::{End, Revolve, cone, revolve},
    surface::patch,
    turn,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "camp",
    name: "Tents, parasol and bunting",
    about: "All the cloth here consists of surfaces without thickness. Half a tent is mirrored into a whole one, the \
            small tent is the large one scaled, turned and moved, one gore is repeated around the pole of the parasol, \
            and one flag along a string.",
    look_at: "The yellow sheets are the ones that were made. Change the size of the small tent, the number of gores \
              and of flags. The sheets have no volume, only an area.",
    variants: &["surface bodies: move, turn, mirror, scale, repeat"],
    settings: &[
        Setting::factor("small", "Size of the small tent", 0.6, 0.4, 0.7),
        Setting::count("gores", "Pairs of gores on the parasol", 4, 3, 7),
        Setting::count("flags", "Flags", 13, 8, 18),
        Setting::angle("facing", "Turn of the small tent", 35.0, -10.0, 70.0),
    ],
    build,
};

/// Half the width, the height and half the depth of the large tent.
const WIDE: f64 = 105.0;
const HIGH: f64 = 135.0;
const DEEP: f64 = 95.0;

/// A flat sheet inside an outline of straight pieces, with holes.
fn sheet(shapes: &mut Shapes, corners: &[Vec3], hole: &[Vec3]) -> Result<Body> {
    let sides = |points: &[Vec3]| -> Result<Vec<_>> {
        points.iter().zip(points.iter().cycle().skip(1)).map(|(from, to)| line(*from, *to)).collect()
    };
    let holes = if hole.is_empty() { Vec::new() } else { vec![sides(hole)?] };
    patch(shapes, &sides(corners)?, &holes)
}

fn area(shapes: &Shapes, bodies: &[Body]) -> Result<f64> {
    bodies.iter().map(|body| Ok(measure(shapes, body)?.area)).sum()
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let small = values.number("small")?;
    let (gores, flags) = (2 * values.count("gores")?, values.count("flags")?);
    let facing = values.angle("facing")?;

    stage.step("Meadow", "The ground, as a flat plate.");
    let ground = block(&mut stage.shapes, Vec3::new(-340.0, -170.0, -8.0), Vec3::new(330.0, 180.0, 0.0))?;
    stage.show("Meadow", Look::Green, ground)?;

    let (roof, front) = half_tent(stage)?;

    stage
        .step("Mirror", "The half of the tent is mirrored at the middle: the other side of the roof and of the front.");
    let middle = mirror(&Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X })?;
    let other_roof = moved(&mut stage.shapes, &roof, &middle)?;
    let other_front = moved(&mut stage.shapes, &front, &middle)?;
    stage.proof(
        "Area of the mirrored roof",
        area(&stage.shapes, std::slice::from_ref(&other_roof))?,
        "mm²",
        area(&stage.shapes, std::slice::from_ref(&roof))?,
    );
    stage.show("Mirrored roof", Look::Red, other_roof.clone())?;
    stage.show("Mirrored front", Look::White, other_front.clone())?;

    stage.step("Back", "Both halves of the front are copied to the back of the tent.");
    let back = Matrix { origin: Vec3::Y * (2.0 * DEEP), ..Matrix::IDENTITY };
    let rear = [moved(&mut stage.shapes, &front, &back)?, moved(&mut stage.shapes, &other_front, &back)?];
    stage.show("Back", Look::White, together(&rear)?)?;

    stage.step("Small tent", format!("The six sheets, scaled to {small:.2}, turned and set down beside."));
    let tent = [roof, other_roof, front, other_front, rear[0].clone(), rear[1].clone()];
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let place = scale(Vec3::ZERO, small)?
        .then(&turn(&axis, -facing)?)
        .then(&Matrix { origin: Vec3::new(225.0, -20.0, 0.0), ..Matrix::IDENTITY });
    let mut little = Vec::new();
    for body in &tent {
        little.push(moved(&mut stage.shapes, body, &place)?);
    }
    let whole = area(&stage.shapes, &tent)?;
    stage.proof("Area of the small tent", area(&stage.shapes, &little)?, "mm²", whole * small * small);
    stage.show("Small tent", Look::Blue, together(&little[..2])?)?;
    stage.show("Small tent, ends", Look::White, together(&little[2..])?)?;

    parasol(stage, gores)?;
    bunting(stage, flags)?;

    stage.step("Camp fire", "Logs on the grass with a flame, so that it looks like a camp.");
    fire(stage)
}

/// The left half of the large tent: a slope of the roof and half of the front with half of the door.
fn half_tent(stage: &mut Stage) -> Result<(Body, Body)> {
    let p = Vec3::new;
    stage.step("Half a tent", "One slope of the roof and the left half of the front, with half of the door open.");
    let shapes = &mut stage.shapes;
    let slope = [p(-WIDE, -DEEP, 0.0), p(0.0, -DEEP, HIGH), p(0.0, DEEP, HIGH), p(-WIDE, DEEP, 0.0)];
    let roof = sheet(shapes, &slope, &[])?;
    let front = [p(-WIDE, -DEEP, 0.0), p(-34.0, -DEEP, 0.0), p(0.0, -DEEP, 78.0), p(0.0, -DEEP, HIGH)];
    let front = sheet(shapes, &front, &[])?;
    stage.show("Roof that is made", Look::Yellow, roof.clone())?;
    stage.show("Front that is made", Look::Yellow, front.clone())?;
    Ok((roof, front))
}

fn parasol(stage: &mut Stage, gores: u32) -> Result<()> {
    stage
        .step("One gore", "A line from the top to the rim and a short edge below it, turned by one share of a circle.");
    let foot = Vec3::new(-225.0, -30.0, 0.0);
    let place = Frame { origin: foot, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: foot, direction: Vec3::Z };
    let outline =
        [crate::draw::border([line(at(3.0, 215.0), at(105.0, 176.0))?, line(at(105.0, 176.0), at(105.0, 160.0))?])];
    let share = TAU / f64::from(gores);
    let step = Revolve { place, borders: &outline, axis, start: 0.0, end: share, solid: false };
    let gore = revolve(&mut stage.shapes, &step)?;

    stage.step("Repeat", format!("{gores} gores around the pole, red and white by turns."));
    let made = copies(&mut stage.shapes, &gore, &circle(&axis, gores, TAU, false)?)?;
    let one = measure(&stage.shapes, &gore)?.area;
    stage.proof("Area of the canopy", area(&stage.shapes, &made)?, "mm²", f64::from(gores) * one);
    let red: Vec<Body> = made.iter().step_by(2).cloned().collect();
    let white: Vec<Body> = made.into_iter().skip(1).step_by(2).collect();
    stage.show("Red gores", Look::Red, together(&red)?)?;
    stage.show("White gores", Look::White, together(&white)?)?;
    let pole = rod(&mut stage.shapes, foot, foot + Vec3::Z * 222.0, 4.0)?;
    let base = rod(&mut stage.shapes, foot, foot + Vec3::Z * 10.0, 28.0)?;
    stage.show("Pole", Look::Steel, pole)?;
    stage.show("Weight", Look::Black, base)
}

fn bunting(stage: &mut Stage, flags: u32) -> Result<()> {
    stage.step("Flags", format!("One small triangle, repeated {flags} times along a string behind the tents."));
    let (from, to, y, z) = (-305.0, 300.0, 150.0, 222.0);
    let step = (to - from) / f64::from(flags);
    let wide = step * 0.8;
    let first = from + step * 0.1;
    let corners = [Vec3::new(first, y, z), Vec3::new(first + wide / 2.0, y, z - 36.0), Vec3::new(first + wide, y, z)];
    let flag = sheet(&mut stage.shapes, &corners, &[])?;
    let row = Row { direction: Vec3::X, count: flags, spacing: step, symmetric: false };
    let made = copies(&mut stage.shapes, &flag, &rows(&row, None)?)?;
    let mut colours: [Vec<Body>; 3] = Default::default();
    for (number, body) in made.into_iter().enumerate() {
        colours[number % 3].push(body);
    }
    for (group, (name, look)) in
        colours.iter().zip([("Yellow flags", Look::Yellow), ("Blue flags", Look::Blue), ("Red flags", Look::Red)])
    {
        stage.show(name, look, together(group)?)?;
    }
    let mut posts = Vec::new();
    for x in [from, to] {
        posts.push(rod(&mut stage.shapes, Vec3::new(x, y, 0.0), Vec3::new(x, y, z + 8.0), 4.0)?);
    }
    stage.show("Posts", Look::Wood, together(&posts)?)?;
    let string = rod(&mut stage.shapes, Vec3::new(from, y, z + 1.0), Vec3::new(to, y, z + 1.0), 1.0)?;
    stage.show("String", Look::Black, string)
}

fn fire(stage: &mut Stage) -> Result<()> {
    let middle = Vec3::new(125.0, -130.0, 4.0);
    let shapes = &mut stage.shapes;
    let log = rod(shapes, middle + Vec3::X * 8.0, middle + Vec3::X * 36.0, 4.5)?;
    let axis = Axis { origin: middle, direction: Vec3::Z };
    let logs = copies(shapes, &log, &circle(&axis, 6, TAU, false)?)?;
    let flame =
        cone(shapes, End { centre: middle, radius: 14.0 }, End { centre: middle + Vec3::Z * 40.0, radius: 0.0 })?;
    let stones = rod(shapes, middle - Vec3::Z * 3.9, middle - Vec3::Z * 1.0, 40.0)?;
    stage.show("Logs", Look::Wood, together(&logs)?)?;
    stage.show("Flame", Look::Yellow, flame)?;
    stage.show("Ashes", Look::Grey, stones)
}
