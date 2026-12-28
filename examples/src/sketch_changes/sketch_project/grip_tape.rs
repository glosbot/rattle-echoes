// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The grip tape of a skateboard, drawn on the top face of the deck.

use super::{OUTLINE, largest, on_face, pieces, sketch_on};
use crate::draw::{arc, at, border, level, polygon, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3,
    sketch::{
        Border,
        shapes::{circle as whole, outline},
    },
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "grip_tape",
    name: "Skateboard with its grip tape",
    about: "A small skateboard. The rough tape on top must have exactly the shape of the deck and a hole over every \
            screw. Its sketch lies on the top face of the deck and begins with the outline of that face, so only the \
            stripe and the round window that decorate it are drawn new.",
    look_at: "The yellow line on the deck is what the sketch took over. The tape lies behind with the same outline and \
              screw holes; the orange lines are what was drawn into it. Change the waist or the length of the deck.",
    variants: &[OUTLINE],
    settings: &[
        Setting::length("long", "Length between the rounded ends", 150.0, 130.0, 190.0),
        Setting::length("wide", "Width of the deck", 56.0, 46.0, 64.0),
        Setting::length("waist", "How far the sides curve in", 6.0, 2.0, 10.0),
        Setting::length("stripe", "Width of the stripe", 12.0, 6.0, 20.0),
    ],
    build,
};

/// The height of the underside of the deck, its thickness, the wheels and the screw holes.
const HIGH: f64 = 30.0;
const DECK: f64 = 8.0;
const WHEEL: f64 = 12.0;
const SCREW: f64 = 2.2;
const TAPE: f64 = 1.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (long, wide) = (values.number("long")?, values.number("wide")?);
    let (waist, stripe) = (values.number("waist")?, values.number("stripe")?);
    let trucks = [-(long / 2.0 - 24.0), long / 2.0 - 24.0];
    let screws: Vec<Vec3> = trucks
        .iter()
        .flat_map(|&x| [at(x - 9.0, -10.0), at(x + 9.0, -10.0), at(x + 9.0, 10.0), at(x - 9.0, 10.0)])
        .collect();

    stage.step("Deck", format!("A deck of {} mm with round ends, waisted sides and eight screw holes.", long + wide));
    let mut borders = vec![deck(long, wide, waist)?];
    borders.extend(screws.iter().map(|&place| round_hole(place, SCREW)));
    let top = raise(&mut stage.shapes, &level(HIGH), &borders, DECK)?;
    stage.show("Deck", Look::Wood, top.clone())?;

    stage.step("Trucks and wheels", "Two axles with four wheels below the deck.");
    let mut axles = Vec::new();
    let mut wheels = Vec::new();
    for x in trucks {
        let foot = [at(x - 8.0, -12.0), at(x + 8.0, -12.0), at(x + 8.0, 12.0), at(x - 8.0, 12.0)];
        axles.push(raise(&mut stage.shapes, &level(WHEEL + 4.0), &[polygon(&foot)?], HIGH - WHEEL - 4.05)?);
        let half = wide / 2.0 - 4.0;
        axles.push(rod(&mut stage.shapes, Vec3::new(x, -half, WHEEL), Vec3::new(x, half, WHEEL), 3.5)?);
        for side in [-1.0, 1.0] {
            let inner = Vec3::new(x, side * (half + 0.05), WHEEL);
            wheels.push(rod(&mut stage.shapes, inner, inner + Vec3::Y * side * 11.0, WHEEL)?);
        }
    }
    stage.show("Trucks", Look::Steel, together(&axles)?)?;
    stage.show("Wheels", Look::Red, together(&wheels)?)?;

    stage.step("Sketch on the deck", "A sketch on the top face of the deck begins with the outline of the face.");
    let (mut drawing, place, face) = sketch_on(&stage.shapes, &top, Vec3::Z, Vec3::new(0.0, 0.0, HIGH + DECK))?;
    let whole_face = deck_area(long, wide, waist) - 8.0 * PI * SCREW * SCREW;
    stage.proof("Area of the face that was taken", face.size, "mm²", whole_face);
    let taken = on_face(&mut stage.shapes, &place, &pieces(&face.borders), 1.3)?;
    stage.show("Outline taken from the deck", Look::Yellow, taken)?;

    stage.step("Draw the decoration", "A slanted stripe and a round window are drawn inside the outline.");
    let first = drawing.curves.len();
    // Stripe and window stay between the screw holes of the two trucks.
    let lean = 6.0;
    let half = wide / 2.0 - waist - 6.0;
    let ring = half.min(9.0);
    let shift = -(stripe + 5.0 + 2.0 * ring) / 2.0;
    let corners = [
        at(shift - lean, -half),
        at(shift - lean + stripe, -half),
        at(shift + lean + stripe, half),
        at(shift + lean, half),
    ];
    outline(&mut drawing, &corners, true)?;
    whole(&mut drawing, at(shift + stripe + 5.0 + ring, 0.0), ring)?;
    let drawn: Vec<_> = (first..drawing.curves.len()).map(|k| drawing.segment(k as u32)).collect::<Result<_>>()?;
    let tape = largest(&drawing)?;

    stage.step("Tape", format!("The sketch pushed up to a tape of {TAPE} mm, laid out behind the board."));
    // The same plane, moved back and down to the ground that the wheels stand on.
    let behind = Frame { origin: Vec3::new(0.0, wide + 85.0, 0.0), ..place };
    let sheet = raise(&mut stage.shapes, &behind, &tape.borders, TAPE)?;
    stage.show("Grip tape", Look::Black, sheet)?;
    let expected = whole_face - stripe * 2.0 * half - PI * ring * ring;
    stage.proof("Area of the tape", tape.size, "mm²", expected);
    let on_tape = Frame { origin: behind.origin + Vec3::Z * TAPE, ..behind };
    let drawn = on_face(&mut stage.shapes, &on_tape, &drawn, 1.3)?;
    stage.mark("Drawn new: stripe and window", drawn)?;

    stage.step("Screws", "Eight screws hold the trucks.");
    let mut heads = Vec::new();
    for &hole in &screws {
        let foot = hole + Vec3::Z * (HIGH + 0.05);
        heads.push(rod(&mut stage.shapes, foot, foot + Vec3::Z * (DECK + 0.6), SCREW - 0.4)?);
    }
    stage.show("Screws", Look::Steel, together(&heads)?)
}

/// The radius of a side that curves in by `waist` over the length `long`.
fn side_radius(long: f64, waist: f64) -> f64 {
    (long * long / 4.0 + waist * waist) / (2.0 * waist)
}

/// The outline of the deck: two half circles and two sides that curve in.
fn deck(long: f64, wide: f64, waist: f64) -> Result<Border> {
    let (x, y) = (long / 2.0, wide / 2.0);
    let radius = side_radius(long, waist);
    let lean = (x / radius).asin();
    let q = FRAC_PI_2;
    Ok(border([
        arc(at(0.0, -y - radius + waist), radius, q + lean, q - lean),
        arc(at(x, 0.0), y, -q, q),
        arc(at(0.0, y + radius - waist), radius, -q + lean, -q - lean),
        arc(at(-x, 0.0), y, q, 3.0 * q),
    ]))
}

/// A rectangle and a whole circle, less the two slices that the curved sides take away.
fn deck_area(long: f64, wide: f64, waist: f64) -> f64 {
    let radius = side_radius(long, waist);
    let slice = radius * radius * (long / 2.0 / radius).asin() - long / 2.0 * (radius - waist);
    long * wide + PI * wide * wide / 4.0 - 2.0 * slice
}
