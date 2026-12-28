// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A fuse cabinet with its door taken off: every plate, window, breaker and terminal is a rectangle around its middle.

use crate::draw::{self, dots, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Vec3,
    curve::Segment,
    measure,
    sketch::{Drawing, areas, shapes::rectangle_about},
    solid::{Extrude, extrude},
};

pub(super) const EXAMPLE: Example = Example {
    key: "fuse_cabinet",
    name: "Fuse cabinet",
    about: "A small electrical cabinet with breakers on slotted rails. The door stands beside it. In a cabinet every part \
            has its place in the middle of something, so each rectangle is drawn from its middle to one corner.",
    look_at: "The orange wires on the right are one breaker, drawn large: three rectangles around one middle, the orange \
              dot. Change the number of breakers and rails, and the cabinet grows around them.",
    variants: &["by its middle"],
    settings: &[
        Setting::count("breakers", "Breakers on each rail", 6, 4, 9),
        Setting::count("rails", "Rails", 2, 1, 3),
        Setting::length("aside", "Gap between door and cabinet", 24.0, 10.0, 60.0),
        Setting::length("depth", "Depth of the cabinet", 50.0, 45.0, 70.0),
    ],
    build,
};

/// Width of a breaker, distance between two rails, thickness of sheet metal and the room around the breakers.
const MODULE: f64 = 18.0;
const ROW: f64 = 68.0;
const SHEET: f64 = 2.0;
const ROOM: f64 = 26.0;

/// The middle of a rectangle, its width and its height.
type Box2 = (Vec3, f64, f64);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (breakers, rails) = (values.count("breakers")?, values.count("rails")?);
    let (gap, depth) = (values.number("aside")?, values.number("depth")?);
    let (w, h) = (f64::from(breakers) * MODULE + 2.0 * ROOM, f64::from(rails) * ROW + 56.0);
    // The front view: x to the right, y up, and z towards the viewer, with 0 at the open front.
    let front = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no frame"))?;
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let whole: Box2 = (Vec3::ZERO, w, h);

    stage.step("Cabinet", "A back plate and a wall around it: two rectangles around the same middle.");
    let back = piece(stage, &front, &[whole], -depth, -depth + SHEET)?;
    let wall = piece(stage, &front, &[whole, (Vec3::ZERO, w - 2.0 * SHEET, h - 2.0 * SHEET)], -depth + SHEET, 0.0)?;
    let ring = (w * h - (w - 2.0 * SHEET) * (h - 2.0 * SHEET)) * (depth - SHEET);
    stage.proof("Volume of the wall", measure(&stage.shapes, &wall)?.volume, "mm³", ring);
    stage.show("Back plate", Look::White, back)?;
    stage.show("Wall", Look::Grey, wall)?;

    stage.step("Rails", "Each rail is a long rectangle with slots, so that the screws find their places.");
    let rows: Vec<f64> = (0..rails).map(|row| h / 2.0 - 52.0 - f64::from(row) * ROW).collect();
    let (long, floor) = (w - 14.0, -depth + SHEET);
    let mut bars = Vec::new();
    for &y in &rows {
        let mut boxes = vec![(at(0.0, y), long, 30.0)];
        let slots = ((long - 20.0) / 20.0) as u32;
        for slot in 0..slots {
            boxes.push((at((f64::from(slot) - f64::from(slots - 1) / 2.0) * 20.0, y), 12.0, 6.0));
        }
        let bar = piece(stage, &front, &boxes, floor, floor + 4.0)?;
        let size = (long * 30.0 - f64::from(slots) * 72.0) * 4.0;
        stage.proof(format!("Volume of rail {}", bars.len() + 1), measure(&stage.shapes, &bar)?.volume, "mm³", size);
        bars.push(bar);
    }
    stage.show("Rails", Look::Steel, together(&bars)?)?;

    stage.step("Breakers", "Three rectangles around one middle: the body, the raised front and the lever.");
    let rail = floor + 4.0;
    let (mut bodies, mut noses, mut levers, mut main) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (number, &y) in rows.iter().enumerate() {
        for place in 0..breakers {
            let x = (f64::from(place) - f64::from(breakers - 1) / 2.0) * MODULE;
            let middle = at(x, y);
            bodies.push(piece(stage, &front, &[(middle, MODULE - 0.8, 48.0)], rail, rail + 24.0)?);
            noses.push(piece(stage, &front, &[(middle, MODULE - 2.4, 26.0)], rail + 24.0, rail + 32.0)?);
            let lever = piece(stage, &front, &[(middle, 7.0, 11.0)], rail + 32.0, rail + 39.0)?;
            match number == 0 && place == 0 {
                true => main.push(lever),
                false => levers.push(lever),
            }
        }
    }
    stage.show("Breakers", Look::White, together(&bodies)?)?;
    stage.show("Breaker fronts", Look::Grey, together(&noses)?)?;
    stage.show("Levers", Look::Black, together(&levers)?)?;
    stage.show("Main lever", Look::Red, together(&main)?)?;

    stage.step("Terminals", "A row of small blocks near the floor of the cabinet, where the cables end.");
    let mut terminals = Vec::new();
    for number in 0..2 * breakers {
        let x = (f64::from(number) - f64::from(2 * breakers - 1) / 2.0) * MODULE / 2.0;
        terminals.push(piece(stage, &front, &[(at(x, -h / 2.0 + 17.0), 7.6, 18.0)], floor, floor + 16.0)?);
    }
    stage.show("Terminals", Look::Green, together(&terminals)?)?;

    stage.step(
        "Door",
        "A plate with a window for a meter and three square holes for push buttons, all around their middles.",
    );
    let aside = Vec3::new(-w - gap, 0.0, 0.0);
    let beside = Frame { origin: aside, ..front };
    let window: Box2 = (at(0.0, h * 0.2), w * 0.56, h * 0.24);
    let buttons = [-0.24, 0.0, 0.24].map(|x| (at(x * w, -h * 0.1), 16.0, 16.0));
    let mut boxes = vec![whole, window];
    boxes.extend(buttons);
    let door = piece(stage, &beside, &boxes, -3.0, 0.0)?;
    let holes = window.1 * window.2 + 3.0 * 256.0;
    stage.proof("Volume of the door", measure(&stage.shapes, &door)?.volume, "mm³", (w * h - holes) * 3.0);
    stage.show("Door", Look::Blue, door)?;
    let case = piece(stage, &beside, &[(window.0, window.1 - 0.4, window.2 - 0.4)], -12.0, 1.0)?;
    let screen = piece(stage, &beside, &[(window.0, window.1 - 14.0, window.2 - 14.0)], 1.0, 2.0)?;
    stage.show("Meter", Look::Black, case)?;
    stage.show("Screen", Look::Green, screen)?;
    for ((middle, ..), look) in buttons.into_iter().zip([Look::Red, Look::Yellow, Look::White]) {
        let cap = piece(stage, &beside, &[(middle, 15.6, 15.6)], -8.0, 4.0)?;
        stage.show(format!("{look:?} button"), look, cap)?;
    }
    let lock = aside + Vec3::new(w / 2.0 - 13.0, 0.0, -h * 0.28);
    let lock = rod(&mut stage.shapes, lock, lock - Vec3::Y * 6.0, 6.0)?;
    stage.show("Lock", Look::Brass, lock)?;

    stage.step("The sketch", "The three rectangles of one breaker, three times as large, around their one middle.");
    let shown = Vec3::new(w / 2.0 + 72.0, 0.0, 0.0);
    let mut drawing = Drawing::default();
    for (wide, high) in [(MODULE - 0.8, 48.0), (MODULE - 2.4, 26.0), (7.0, 11.0)] {
        rectangle_about(&mut drawing, Vec3::ZERO, at(1.5 * wide, 1.5 * high))?;
    }
    let seen = (0..drawing.curves.len() as u32)
        .map(|n| {
            let line = drawing.segment(n)?;
            draw::line(front.point(line.start_point()) + shown, front.point(line.end_point()) + shown)
        })
        .collect::<Result<Vec<Segment>>>()?;
    let seen = wires(&mut stage.shapes, &seen, 1.6)?;
    stage.mark("Lines of one breaker", seen)?;
    let middle = dots(&mut stage.shapes, &[shown], 6.0)?;
    stage.mark("Middle of the three", middle)
}

/// The rectangles of one sketch, the first one outside and the others holes in it, pushed between two heights.
fn piece(stage: &mut Stage, place: &Frame, boxes: &[Box2], start: f64, end: f64) -> Result<Body> {
    let mut drawing = Drawing::default();
    for &(middle, wide, high) in boxes {
        rectangle_about(&mut drawing, middle, middle + Vec3::new(wide / 2.0, high / 2.0, 0.0))?;
    }
    let found = areas(&drawing)?;
    let area = found.iter().max_by_key(|a| a.borders.len()).ok_or_else(|| Error::broken("no area"))?;
    let step = Extrude { place: *place, borders: &area.borders, start, end, taper: [0.0; 2], solid: true };
    extrude(&mut stage.shapes, &step)
}
