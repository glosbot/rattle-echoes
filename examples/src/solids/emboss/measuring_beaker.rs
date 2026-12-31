// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A measuring beaker: a cone with a volume scale that stands out of its wall or is cut into it.

use super::{bold_font, face_on, words};
use crate::draw::{arc, border, line};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec2, Vec3, cut,
    deform::{Emboss, Stamp, emboss},
    join,
    relief::{Relief, Seat},
    sketch::Area,
    solid::{End, cone, torus},
    surface::Surface,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "measuring_beaker",
    name: "Measuring beaker",
    about: "A beaker with a scale in millilitres on its conical wall. The marks are drawn on the unrolled cone, as arcs \
            around its tip, so every mark is level and keeps its length. Each stands where the beaker holds that much.",
    look_at: "Look at the front: long marks with numbers every 50 ml, short ones between. Cut them into the wall instead, \
              or widen the top: the marks move apart or closer so that they stay right.",
    variants: &["wrapped around a cylinder or a cone"],
    settings: &[
        Setting::length("top", "Radius at the top", 36.0, 31.0, 40.0),
        Setting::choice("every", "A mark every", &["10 ml", "20 ml"]),
        Setting::choice("relief", "Marks", &["Raised", "Cut in"]),
        Setting::length("height", "Height or depth of the marks", 0.8, 0.6, 1.0),
    ],
    build,
};

/// The radius of the outside at the bottom, the height, and the thickness of the wall and of the floor.
const BOTTOM: f64 = 28.0;
const HIGH: f64 = 90.0;
const WALL: f64 = 2.0;
/// The width of a mark, the size of the numbers, and where the marks begin, in millimetres around from the front.
const THIN: f64 = 0.9;
const DIGITS: f64 = 6.0;
const FROM: f64 = -12.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (top, height) = (values.number("top")?, values.number("height")?);
    let every = if values.choice("every")? == "10 ml" { 10 } else { 20 };
    let relief = if values.choice("relief")? == "Raised" { Relief::Raised } else { Relief::Cut };
    let slope = (top - BOTTOM) / HIGH;
    let outer = |z: f64| BOTTOM + slope * z;

    stage.step("Beaker", "A cone with a wall and a floor of 2 mm, and a rolled rim.");
    let plain = beaker(&mut stage.shapes, top)?;
    stage.before("Beaker without scale", plain.clone())?;

    stage.step("Scale", "The height for each volume follows from the inside of the cone, filled from the floor.");
    // Inside the radius is a at the floor and grows by `slope` per millimetre: V = pi ((a + s h)^3 - a^3) / (3 s)
    let floor = outer(WALL) - WALL;
    let level = |volume: f64| WALL + ((floor.powi(3) + 3.0 * slope * volume / PI).cbrt() - floor) / slope;
    // Unrolled, the tip of the cone is the middle of all level lines. The seat is half way up.
    let half = slope.atan();
    let seat_height = HIGH / 2.0;
    let tip = Vec3::new(0.0, -outer(seat_height) / half.sin(), 0.0);
    let flat = |z: f64, around: f64| {
        let far = outer(z) / half.sin();
        let turn = around / outer(z) * half.sin();
        (tip + Vec3::new(turn.sin(), turn.cos(), 0.0) * far, turn)
    };
    let font = bold_font()?;
    let mut areas: Vec<Area> = Vec::new();
    let mut highest = 0;
    let mut volume = every * 2;
    while level(f64::from(volume) * 1000.0) < HIGH - 9.0 {
        let z = level(f64::from(volume) * 1000.0);
        let long = volume % 50 == 0 || (every == 20 && volume % 100 == 0);
        let length = if long { 14.0 } else { 7.0 };
        areas.push(mark(tip, outer(z) / half.sin(), [flat(z, FROM).1, flat(z, FROM + length).1])?);
        if long {
            let (middle, turn) = flat(z, FROM + length + 9.0);
            areas.extend(words(&font, &volume.to_string(), DIGITS, Vec2::new(middle.x, middle.y), -turn)?);
        }
        highest = volume;
        volume += every;
    }
    let (middle, turn) = flat(level(f64::from(highest) * 1000.0) + 6.0, FROM + 6.0);
    areas.extend(words(&font, "ml", DIGITS, Vec2::new(middle.x, middle.y), -turn)?);

    stage.step(
        "Emboss",
        format!(
            "The flat scale is wrapped around the cone, {height} mm high or deep, up to the mark for {highest} ml."
        ),
    );
    let seat = Seat { point: Vec3::new(0.0, -outer(seat_height), seat_height), direction: Vec3::X };
    let face = face_on(
        &stage.shapes,
        &plain,
        |surface| matches!(surface, Surface::Cone { radius, .. } if *radius > BOTTOM - WALL / 2.0),
    )?;
    let stamp = Stamp::Areas { areas: &areas, height, slope: 0.0 };
    let done = emboss(&mut stage.shapes, &plain, &Emboss { face, seat, stamp, relief }, 0.0008)?.body;
    stage.note("Holds up to the highest mark", f64::from(highest), "");
    stage.note("Height of that mark", level(f64::from(highest) * 1000.0), "mm");
    if relief == Relief::Raised {
        // The marks in a colour of their own: what stands a little outside of the wall.
        let larger = beaker_outside(&mut stage.shapes, top, 0.02)?;
        let marks = cut(&stage.shapes, &done, &[&larger])?;
        stage.show("Beaker", Look::White, plain)?;
        stage.show("Scale", Look::Blue, marks)?;
    } else {
        stage.show("Beaker", Look::White, done)?;
    }
    Ok(())
}

/// A mark as a piece of a ring around the tip, between two angles from straight up.
fn mark(tip: Vec3, far: f64, turns: [f64; 2]) -> Result<Area> {
    let (from, to) = (FRAC_PI_2 - turns[1], FRAC_PI_2 - turns[0]);
    let (inner, outer) = (far - THIN / 2.0, far + THIN / 2.0);
    let point = |radius: f64, angle: f64| tip + Vec3::new(angle.cos(), angle.sin(), 0.0) * radius;
    let sides = [
        arc(tip, outer, from, to),
        line(point(outer, to), point(inner, to))?,
        arc(tip, inner, to, from),
        line(point(inner, from), point(outer, from))?,
    ];
    let size = THIN * far * (to - from);
    Ok(Area { place: Frame::WORLD, borders: vec![border(sides)], size, centre: point(far, (from + to) / 2.0) })
}

/// The outside of the beaker, rim and all, larger by `more`.
fn beaker_outside(shapes: &mut Shapes, top: f64, more: f64) -> Result<Body> {
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius: radius + more };
    let slope = (top - BOTTOM) / HIGH;
    let wall = cone(shapes, end(-more, BOTTOM - slope * more), end(HIGH, top))?;
    let ring = Axis { origin: Vec3::Z * HIGH, direction: Vec3::Z };
    let rim = torus(shapes, &ring, top - 0.5, 1.6 + more)?;
    join(shapes, &[&wall, &rim])
}

/// The beaker: the outside without the room inside.
fn beaker(shapes: &mut Shapes, top: f64) -> Result<Body> {
    let outside = beaker_outside(shapes, top, 0.0)?;
    let slope = (top - BOTTOM) / HIGH;
    let end = |z: f64| End { centre: Vec3::Z * z, radius: BOTTOM + slope * z - WALL };
    let room = cone(shapes, end(WALL), end(HIGH + 6.0))?;
    cut(shapes, &outside, &[&room])
}
