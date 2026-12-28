// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two rows that are not square to each other: billiard balls in their triangle.

use crate::draw::{arc, at, border, level, line, raise, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut, intersect, moved,
    pattern::{Row, copies, rows, without},
    sketch::Border,
    solid::{End, cone, cuboid, sphere},
    turn,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "billiard_rack",
    name: "Table-top billiards",
    about: "Balls lie closest when each one touches six others. Two rows with 60 degrees between them do that. They make \
            a slanted square of places, and the half that lies beyond the triangle is left out. The wooden rack follows \
            the corners of the pattern.",
    look_at: "The yellow ball in front is the original. Open the angle: at 90 degrees the balls stand in squares, and the \
              rack grows wider. The rack floats above the cloth; bring it down to 0.",
    variants: &["two directions at any angle", "two directions", "single copies left out"],
    settings: &[
        Setting::count("lines", "Balls on each side", 5, 3, 6),
        Setting::angle("angle", "Angle between the two rows", 60.0, 60.0, 90.0),
        Setting::length("gap", "Gap between the balls", 0.5, 0.5, 6.0),
        Setting::length("lift", "Height of the rack", 0.0, 0.0, 40.0),
    ],
    build,
};

/// The radius of a ball, and the wall and the height of the rack.
const BALL: f64 = 10.0;
const WALL: f64 = 4.0;
const HIGH: f64 = 11.0;
/// The colours of the lines, from the first ball on.
const COLOURS: [(&str, Look); 6] = [
    ("Yellow", Look::Yellow),
    ("Blue", Look::Blue),
    ("Red", Look::Red),
    ("Green", Look::Green),
    ("Copper", Look::Copper),
    ("Steel", Look::Steel),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lines, angle) = (values.count("lines")?, values.angle("angle")?);
    let pitch = 2.0 * BALL + values.number("gap")?;

    stage.step("First ball", "A ball of 20 mm at the front corner of the triangle, on the cloth.");
    let ball = sphere(&mut stage.shapes, Vec3::Z * BALL, BALL)?;

    stage.step(
        "Two rows at an angle",
        format!("{lines} balls to the right and {lines} to the left, {:.0} degrees between them.", angle.to_degrees()),
    );
    let way = |side: f64| Vec3::new(side * (angle / 2.0).sin(), (angle / 2.0).cos(), 0.0);
    let row = |side| Row { direction: way(side), count: lines, spacing: pitch, symmetric: false };
    let all = rows(&row(1.0), Some(&row(-1.0)))?;
    let every = together(&copies(&mut stage.shapes, &ball, &all)?)?;
    stage.tool("All places of the two rows", every)?;

    stage.step("Only the triangle", "Where a ball is too many steps away on both rows together, the copy is left out.");
    let steps = |number: usize| (number / lines as usize, number % lines as usize);
    let beyond = |number: &usize| steps(*number).0 + steps(*number).1 >= lines as usize;
    let places = without(&all, &(0..all.len()).filter(beyond).collect::<Vec<_>>())?;
    stage.proof("Balls", places.len() as f64, "", f64::from(lines * (lines + 1) / 2));
    let kept: Vec<_> = (0..all.len()).filter(|number| !beyond(number)).map(steps).collect();

    stage.step("Colours", "Each line has a colour, and every second ball a white cap on both sides.");
    // The balls lie as they rolled: the middle of a striped one is turned to the viewer and a little up.
    let band = Frame::new(Vec3::Z * BALL, Vec3::new(0.45, 0.25, 0.85), Vec3::X).unwrap_or(Frame::WORLD);
    let slab = cuboid(&mut stage.shapes, &band, Vec3::new(30.0, 30.0, 10.5))?;
    let striped = intersect(&stage.shapes, &ball, &slab)?;
    let caps = cut(&stage.shapes, &ball, &[&slab])?;
    let (mut lots, mut white) = (vec![Vec::new(); lines as usize], Vec::new());
    for (place, (right, left)) in places.iter().zip(kept) {
        let is_striped = (right + 2 * left) % 3 == 1;
        lots[right + left].push(moved(&mut stage.shapes, if is_striped { &striped } else { &ball }, place)?);
        if is_striped {
            white.push(moved(&mut stage.shapes, &caps, place)?);
        }
    }
    for (balls, (name, look)) in lots.iter().zip(COLOURS) {
        stage.show(format!("{name} balls"), look, together(balls)?)?;
    }
    stage.show("White caps", Look::White, together(&white)?)?;

    stage.step("Rack", "A wooden frame with round corners around the three outer balls.");
    let far = pitch * f64::from(lines - 1);
    let corners = [Vec3::ZERO, way(1.0) * far, way(-1.0) * far];
    let place = level(2.0 + values.number("lift")?);
    let borders = [around(&corners, BALL + 0.3 + WALL)?, reversed(around(&corners, BALL + 0.3)?)];
    let rack = raise(&mut stage.shapes, &place, &borders, HIGH)?;
    stage.show("Rack", Look::Wood, rack)?;

    stage.step("Table", "A piece of the table with its cloth, the white ball and a cue.");
    let (side, deep) = (corners[1].x + 33.0, corners[1].y + 32.0);
    table(stage, side, deep)
}

/// The outline at this distance around some corners, counter-clockwise: an arc at each of them.
fn around(corners: &[Vec3], radius: f64) -> Result<Border> {
    let mut pieces = Vec::new();
    for (number, corner) in corners.iter().enumerate() {
        let before = *corner - corners[(number + corners.len() - 1) % corners.len()];
        let after = corners[(number + 1) % corners.len()] - *corner;
        let from = before.y.atan2(before.x) - FRAC_PI_2;
        let turned = (after.y.atan2(after.x) - before.y.atan2(before.x)).rem_euclid(TAU);
        let bend = arc(*corner, radius, from, from + turned);
        // The straight side is as long as the way to the next corner.
        let start = bend.end_point();
        pieces.extend([bend, line(start, start + after)?]);
    }
    Ok(border(pieces))
}

fn reversed(outline: Border) -> Border {
    border(outline.iter().rev().map(|(_, piece)| piece.reversed()))
}

fn table(stage: &mut Stage, side: f64, deep: f64) -> Result<()> {
    let (low, high) = (at(-side, -88.0), at(side, deep));
    let edge = at(8.0, 8.0);
    let shapes = &mut stage.shapes;
    let cloth = raise(shapes, &level(-4.0), &[rounded_rectangle(low, high, 3.0)?], 4.0)?;
    let borders = [rounded_rectangle(low - edge, high + edge, 11.0)?, reversed(rounded_rectangle(low, high, 3.0)?)];
    let rail = raise(shapes, &level(-7.0), &borders, 13.5)?;
    let white = sphere(shapes, Vec3::new(0.0, -44.0, BALL), BALL)?;
    let (tip, handle) = cue(shapes, Vec3::new(2.0, -56.5, BALL + 1.5))?;
    stage.show("Cloth", Look::Green, cloth)?;
    stage.show("Rail", Look::Wood, rail)?;
    stage.show("White ball", Look::White, white)?;
    stage.show("Tip of the cue", Look::Blue, tip)?;
    stage.show("Cue", Look::Wood, handle)
}

/// The front part of a cue that points at the white ball, slightly from above.
fn cue(shapes: &mut Shapes, end: Vec3) -> Result<(Body, Body)> {
    let along = |from: f64, to: f64, thin: f64, thick: f64, shapes: &mut Shapes| {
        let [low, high] = [(from, thin), (to, thick)].map(|(y, radius)| End { centre: -Vec3::Y * y, radius });
        cone(shapes, low, high)
    };
    let (tip, wood) = (along(0.0, 3.0, 1.9, 2.2, shapes)?, along(3.0, 115.0, 2.2, 3.5, shapes)?);
    let slant = turn(&echoes_kernel::Axis { origin: Vec3::ZERO, direction: Vec3::X }, -0.12)?;
    let place = slant.then(&Matrix { origin: end, ..Matrix::IDENTITY });
    Ok((moved(shapes, &tip, &place)?, moved(shapes, &wood, &place)?))
}
