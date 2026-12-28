// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A window with two sashes and a shutter: every part of it is drawn with rectangles, in all three ways.

use crate::draw::{self, block, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Vec3,
    curve::Segment,
    measure, moved,
    sketch::{
        Drawing, areas,
        shapes::{rectangle, rectangle_about, rectangle_turned},
    },
    solid::{Extrude, extrude},
    turn,
};

pub(super) const EXAMPLE: Example = Example {
    key: "window",
    name: "Window with shutter",
    about: "A window in a piece of wall. The wall, the frame and each sash are two or more rectangles, one inside the \
            other. The panes are rectangles drawn around their middles, and the slats of the shutter are turned \
            rectangles.",
    look_at: "The orange wires are the sketches: one sash on the right, and the sloping slats seen from the side on the \
              left. Open the sash, tilt the slats and change the number of panes.",
    variants: &["by two corners", "by three corners, turned", "by its middle"],
    settings: &[
        Setting::length("width", "Width of the opening", 150.0, 120.0, 180.0),
        Setting::length("height", "Height of the opening", 140.0, 110.0, 160.0),
        Setting::count("panes", "Panes in each sash", 3, 1, 4),
        Setting::angle("slope", "Slope of the slats", 40.0, 15.0, 60.0),
        Setting::angle("open", "Opening of the right sash", 55.0, 0.0, 100.0),
    ],
    build,
};

/// Widths of the frame and of a sash, the gap around a sash, and the width and thickness of a slat.
const FRAME: f64 = 9.0;
const SASH: f64 = 8.0;
const GAP: f64 = 0.6;
const BAR: f64 = 4.0;
const SLAT: [f64; 2] = [11.5, 2.4];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wide, high) = (values.number("width")? / 2.0, values.number("height")? / 2.0);
    let (panes, slope) = (values.count("panes")?, values.angle("slope")?);
    // The sketches stand upright: x to the right, y up, and z towards the viewer.
    let front = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no frame"))?;
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);

    stage.step("Wall", "Two rectangles by two corners each: the piece of wall, and the opening in it.");
    let shutter = [-2.0 * wide - 6.0, -wide - 6.0];
    let mut wall = Drawing::default();
    rectangle(&mut wall, at(shutter[0] - 14.0, -high - 28.0), at(wide + 24.0, high + 24.0))?;
    rectangle(&mut wall, at(-wide, -high), at(wide, high))?;
    let body = slab(stage, &front, &wall, [-15.0, 15.0])?;
    stage.show("Wall", Look::White, body)?;
    let sill =
        block(&mut stage.shapes, Vec3::new(-wide - 8.0, -27.0, -high - 7.0), Vec3::new(wide + 8.0, -15.0, -high))?;
    stage.show("Sill", Look::Grey, sill)?;

    stage.step("Window frame", format!("Two rectangles by two corners, {FRAME} mm apart."));
    let mut frame = Drawing::default();
    rectangle(&mut frame, at(-wide, -high), at(wide, high))?;
    rectangle(&mut frame, at(-wide + FRAME, -high + FRAME), at(wide - FRAME, high - FRAME))?;
    let body = slab(stage, &front, &frame, [-3.0, 11.0])?;
    let size = 4.0 * (wide * high - (wide - FRAME) * (high - FRAME));
    stage.proof("Volume of the frame", measure(&stage.shapes, &body)?.volume, "mm³", size * 14.0);
    stage.show("Window frame", Look::Wood, body)?;

    stage.step("Sashes", format!("Each sash is a rectangle with {panes} holes, each hole drawn around its middle."));
    let (outer, up) = (wide - FRAME - GAP, high - FRAME - GAP);
    let sash_width = outer - GAP / 2.0;
    let pane = [sash_width / 2.0 - SASH, (2.0 * (up - SASH) - BAR * f64::from(panes - 1)) / f64::from(panes) / 2.0];
    let mut glass = Vec::new();
    let mut sashes = Vec::new();
    for side in [-1.0, 1.0] {
        let middle = side * (GAP / 2.0 + sash_width / 2.0);
        let mut drawing = Drawing::default();
        rectangle(&mut drawing, at(middle - sash_width / 2.0, -up), at(middle + sash_width / 2.0, up))?;
        let mut pieces = Vec::new();
        for row in 0..panes {
            let height = -up + SASH + pane[1] + f64::from(row) * (2.0 * pane[1] + BAR);
            let centre = at(middle, height);
            let mut own = Drawing::default();
            rectangle_about(&mut drawing, centre, centre + at(pane[0], pane[1]))?;
            rectangle_about(&mut own, centre, centre + at(pane[0], pane[1]))?;
            pieces.push(slab(stage, &front, &own, [6.0, 8.0])?);
        }
        sashes.push(slab(stage, &front, &drawing, [3.0, 11.0])?);
        glass.push(together(&pieces)?);
    }
    let size = 2.0 * sash_width * up - f64::from(panes) * 4.0 * pane[0] * pane[1];
    stage.proof("Volume of a sash", measure(&stage.shapes, &sashes[0])?.volume, "mm³", size * 8.0);
    stage.show("Left sash", Look::Wood, sashes[0].clone())?;
    stage.show("Left glass", Look::Clear, glass[0].clone())?;

    stage.step("Open the right sash", "It swings out on hinges at its right edge.");
    let hinge = Axis { origin: Vec3::new(outer, -11.0, 0.0), direction: Vec3::Z };
    let swing = turn(&hinge, values.angle("open")?)?;
    let sash = moved(&mut stage.shapes, &sashes[1], &swing)?;
    stage.show("Right sash", Look::Wood, sash)?;
    let pane_body = moved(&mut stage.shapes, &glass[1], &swing)?;
    stage.show("Right glass", Look::Clear, pane_body)?;

    stage.step("Shutter", "A frame on the wall beside the window, again two rectangles by two corners.");
    let rim = 8.0;
    let mut around = Drawing::default();
    rectangle(&mut around, at(shutter[0], -high), at(shutter[1], high))?;
    rectangle(&mut around, at(shutter[0] + rim, -high + rim), at(shutter[1] - rim, high - rim))?;
    let body = slab(stage, &front, &around, [15.0, 27.0])?;
    stage.show("Shutter frame", Look::Green, body)?;

    stage.step(
        "Slats",
        format!(
            "Each slat, seen from the side, is a rectangle by three corners: {} x {} mm, turned by the slope.",
            SLAT[0], SLAT[1]
        ),
    );
    // A side view: x of this sketch is towards the viewer, y up, and it is pushed along the width of the shutter.
    let side = Frame::new(Vec3::new(shutter[0] + rim, 0.0, 0.0), Vec3::X, -Vec3::Y)
        .ok_or_else(|| Error::broken("no frame"))?;
    let count = ((2.0 * (high - rim)) / 12.0) as u32;
    let step = 2.0 * (high - rim) / f64::from(count);
    let long = shutter[1] - shutter[0] - 2.0 * rim;
    let along = at(slope.cos(), -slope.sin()) * SLAT[0];
    let thick = at(slope.sin(), slope.cos()) * SLAT[1];
    let mut slats = Vec::new();
    for number in 0..count {
        let middle = at(21.0, -high + rim + step * (f64::from(number) + 0.5));
        let corner = middle - (along + thick) / 2.0;
        let mut own = Drawing::default();
        rectangle_turned(&mut own, corner, corner + along, corner + thick)?;
        slats.push(slab(stage, &side, &own, [0.0, long])?);
    }
    let slats = together(&slats)?;
    let size = SLAT[0] * SLAT[1] * long * f64::from(count);
    stage.proof("Volume of the slats", measure(&stage.shapes, &slats)?.volume, "mm³", size);
    stage.show("Slats", Look::Green, slats)?;

    stage.step("The sketches", "The rectangles of a sash beside the wall, and on the other side three slats seen from the side, three times as large.");
    let beside = Vec3::new(wide + 36.0 + sash_width / 2.0, 0.0, 0.0);
    let mut sash = Drawing::default();
    rectangle(&mut sash, at(-sash_width / 2.0, -up), at(sash_width / 2.0, up))?;
    for row in 0..panes {
        let centre = at(0.0, -up + SASH + pane[1] + f64::from(row) * (2.0 * pane[1] + BAR));
        rectangle_about(&mut sash, centre, centre + at(pane[0], pane[1]))?;
    }
    let mut seen = lines(&sash, &front, beside)?;
    let mut profiles = Drawing::default();
    for number in -1..=1 {
        let corner = at(shutter[0] - 65.0, f64::from(number) * 32.0) - (along + thick) * 1.5;
        rectangle_turned(&mut profiles, corner, corner + along * 3.0, corner + thick * 3.0)?;
    }
    seen.extend(lines(&profiles, &front, Vec3::ZERO)?);
    let seen = wires(&mut stage.shapes, &seen, 1.4)?;
    stage.mark("Lines of the sketches", seen)
}

/// The area of a drawing with the most borders, pushed between two heights above its plane.
fn slab(stage: &mut Stage, place: &Frame, drawing: &Drawing, [start, end]: [f64; 2]) -> Result<Body> {
    let found = areas(drawing)?;
    let area = found.iter().max_by_key(|a| a.borders.len()).ok_or_else(|| Error::broken("no area"))?;
    let step = Extrude { place: *place, borders: &area.borders, start, end, taper: [0.0; 2], solid: true };
    extrude(&mut stage.shapes, &step)
}

/// The lines of a flat drawing where they lie in space, moved aside.
fn lines(drawing: &Drawing, place: &Frame, aside: Vec3) -> Result<Vec<Segment>> {
    let lift = |p: Vec3| place.point(p) + aside;
    (0..drawing.curves.len() as u32)
        .map(|n| {
            let piece = drawing.segment(n)?;
            draw::line(lift(piece.start_point()), lift(piece.end_point()))
        })
        .collect()
}
